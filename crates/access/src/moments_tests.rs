//! Which reads change with the time alone (issue #1166).
//!
//! Closest test: `a_read_about_a_moment_never_comes_from_the_cache` in `crates/services/tests/cache.rs`, which proves on one collection
//! that such a read is made again. It cannot be extended to every way a rule reaches a read without a data model for each; here the
//! question is asked directly.

use super::*;
use crate::decide::tests::grant;
use serde_json::{json, Value};

fn collection(name: &str, fields: Vec<Field>) -> Collection {
    Collection {
        collection: name.into(),
        fields,
        ..Default::default()
    }
}

/// A read rule of `role` on `coll`.
fn rule(role: &str, coll: &str, using: Value) -> RowPolicy {
    RowPolicy {
        id: 1,
        role_id: role.into(),
        collection: coll.into(),
        privilege: "select".into(),
        name: "rule".into(),
        using_expr: Some(using),
        check_expr: None,
    }
}

fn from_today() -> Value {
    json!({"starts_at": {"_gte": {"_fn": "today"}}})
}

/// Articles have authors, an author has a boss (an author) and venues (through `visits`); pages have no relation. The public and
/// the editors read everything, under `policy`.
async fn world(policy: RowPolicy) -> Access {
    let relation = |name: &str, to: &str| Field {
        related_collection: Some(to.into()),
        ..Field::new(name, FieldType::M2o)
    };
    let venues = Field {
        junction_collection: Some("visits".into()),
        ..relation("venues", "venues")
    };
    let names = ["articles", "authors", "venues", "visits", "pages"];
    let grants = names
        .iter()
        .flat_map(|c| [ANON_ROLE, "editor"].map(|role| grant(role, c, "select", "allow")));
    let snap = Snapshot {
        collections: vec![
            collection("articles", vec![relation("author", "authors")]),
            collection("authors", vec![relation("boss", "authors"), venues]),
            collection("venues", vec![]),
            collection("visits", vec![]),
            collection("pages", vec![]),
        ],
        grants: grants.collect(),
        row_policies: vec![policy],
        ..Default::default()
    };
    Access::build(snap).await.unwrap()
}

fn editor() -> Caller {
    Caller {
        user: Some("u1".into()),
        roles: vec!["editor".into()],
        ..Caller::anon()
    }
}

#[tokio::test]
async fn a_rule_about_a_moment_counts_for_every_read_that_can_reach_it() {
    let q = Query::default();
    for (on, moving) in [
        ("articles", vec!["articles"]),
        ("authors", vec!["articles", "authors"]),
        ("venues", vec!["articles", "authors", "venues"]),
        ("visits", vec!["articles", "authors", "visits"]),
        ("pages", vec!["pages"]),
    ] {
        let a = world(rule(ANON_ROLE, on, from_today())).await;
        for read in ["articles", "authors", "venues", "visits", "pages"] {
            let expected = moving.contains(&read);
            for who in [Caller::anon(), editor()] {
                let moves = a.moves_with_time(&who, read, &q);
                assert_eq!(moves, expected, "a rule on {on}, a read of {read}");
            }
        }
    }
}

#[tokio::test]
async fn a_rule_the_caller_never_meets_does_not_count() {
    let q = Query::default();
    let of_editors = world(rule("editor", "articles", from_today())).await;
    assert!(of_editors.moves_with_time(&editor(), "articles", &q));
    assert!(!of_editors.moves_with_time(&Caller::anon(), "articles", &q));
    assert!(!of_editors.moves_with_time(&Caller::system(None), "articles", &q));
    // A role based on the editors holds their grants, so it meets their rule too (issue #1128).
    let based = Caller {
        roles: vec!["chief".into()],
        held: vec!["editor".into()],
        ..editor()
    };
    assert!(of_editors.moves_with_time(&based, "articles", &q));
    let writes = RowPolicy {
        privilege: "update".into(),
        ..rule("editor", "articles", from_today())
    };
    let no_grant = rule("editor", "elsewhere", from_today());
    let fixed = rule(
        "editor",
        "articles",
        json!({"starts_at": {"_gte": "2026-01-01"}}),
    );
    for policy in [writes, fixed] {
        let a = world(policy).await;
        assert!(!a.moves_with_time(&editor(), "articles", &q));
    }
    let a = world(no_grant).await;
    assert!(
        !a.moves_with_time(&editor(), "elsewhere", &q),
        "not in force"
    );
}

#[tokio::test]
async fn a_filter_about_a_moment_counts_for_everyone() {
    let a = world(rule(ANON_ROLE, "pages", from_today())).await;
    let reads = |filter: Value| Query {
        filter: Some(filter),
        ..Query::default()
    };
    for who in [Caller::anon(), Caller::system(None)] {
        let now = json!({"_and": [{"author": {"born": {"_lt": {"_fn": "now"}}}}]});
        for moving in [from_today(), now] {
            assert!(a.moves_with_time(&who, "articles", &reads(moving)));
        }
        let own = json!({"author": {"_eq": {"_fn": "auth.uid"}}});
        assert!(!a.moves_with_time(&who, "articles", &reads(own)));
    }
}
