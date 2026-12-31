//! Each kind of caller held back by a row policy gets the refusal that fits it (issue #578).
//!
//! New tests: the closest one is `authors_only_change_their_own_articles` (`crates/services/tests/items.rs`), which runs against the
//! database with a signed-in person only; an internal caller and the pure choice of message for each kind cannot be reached from there.

use super::{by_row_policies, names_a_policy, policies, refusal, sent, verb, Doing, Stage};
use headla_access::Access;
use headla_core::items::told;
use headla_core::*;
use serde_json::{json, Value};

fn rule(name: &str, using: Value) -> RowPolicy {
    RowPolicy {
        id: 1,
        role_id: "author".into(),
        collection: "files".into(),
        privilege: "update".into(),
        name: name.into(),
        using_expr: Some(using),
        check_expr: None,
    }
}

fn own() -> RowPolicy {
    rule(
        "own files",
        json!({"uploaded_by": {"_eq": {"_fn": "auth.uid"}}}),
    )
}

fn drafts() -> RowPolicy {
    rule("drafts only", json!({"status": {"_eq": "draft"}}))
}

/// The message of the refusal of a change of a file.
fn said(kind: CallerKind, rules: &[&RowPolicy]) -> String {
    said_at(Stage::Item, kind, rules)
}

/// The message of the refusal of a change of a file at `stage`.
fn said_at(stage: Stage, kind: CallerKind, rules: &[&RowPolicy]) -> String {
    let doing = Doing {
        verb: verb("update"),
        what: "files",
        stage,
    };
    match refusal(kind, &doing, rules) {
        ApiError::ForbiddenBecause(m) => {
            // Issue #1639: whoever reads a kept refusal later can tell whether it says the name of a policy.
            let quoted = |p: &&RowPolicy| m.contains(&format!("\"{}\"", told(&p.name)));
            let named = rules.iter().any(quoted);
            assert_eq!(names_a_policy(&m), named, "{m}");
            m
        }
        other => format!("not a reason: {other:?}"),
    }
}

#[test]
fn a_rule_about_the_signed_in_person_tells_each_caller_what_fits_it() {
    let own = own();
    assert_eq!(
        said(CallerKind::Person, &[&own]),
        "Not allowed by the row policies: your role may change only files that are yours."
    );
    assert_eq!(
        said(CallerKind::Token, &[&own]),
        "Not allowed by the row policies: this token's role may change only files of the signed-in person, and an API token is no \
         person. Sign in to change your own files."
    );
    assert_eq!(
        said(CallerKind::Anonymous, &[&own]),
        "not a reason: Forbidden"
    );
    // Issue #799: the person owns the file, but the new values would no longer be theirs (the CHECK refused, not the USING).
    assert_eq!(
        said_at(Stage::NewValues, CallerKind::Person, &[&own]),
        "Not allowed by the row policies: your role may change files only in a way that keeps them yours."
    );
    // Issue #799: permissive policies are joined with OR, so every policy in force refused; the ownership sentence names the others.
    let drafts = drafts();
    let names = rule("published", json!({"status": {"_eq": "published"}}));
    assert_eq!(
        said(CallerKind::Person, &[&own, &drafts]),
        "Not allowed by the row policies: your role may change only files that are yours or that its row policy \"drafts only\" \
         allows."
    );
    assert_eq!(
        said_at(Stage::NewValues, CallerKind::Person, &[&drafts, &own, &names]),
        "Not allowed by the row policies: your role may change files only in a way that keeps them yours or that one of its row \
         policies \"drafts only\", \"published\" allows."
    );
}

#[test]
fn a_token_held_back_by_both_kinds_of_rule_is_told_it_is_no_person() {
    let (own, drafts) = (own(), drafts());
    assert!(said(CallerKind::Token, &[&drafts, &own]).contains("an API token is no person"));
    // Issue #799: the other rule that refused is named too.
    assert_eq!(
        said(CallerKind::Token, &[&drafts, &own]),
        "Not allowed by the row policies: this token's role may change only files of the signed-in person or that its row policy \
         \"drafts only\" allows, and an API token is no person. Sign in to change your own files."
    );
}

#[test]
fn a_rule_that_is_not_about_the_person_is_named_by_its_own_name() {
    let drafts = drafts();
    assert_eq!(
        said(CallerKind::Token, &[&drafts]),
        "Not allowed by the row policies of this token's role: \"drafts only\"."
    );
    assert_eq!(
        said(CallerKind::Person, &[&drafts]),
        "Not allowed by the row policies of your role: \"drafts only\"."
    );
    // Issue #1794: a long name is cut.
    let long = rule(&"é".repeat(1000), json!({"status": {"_eq": "draft"}}));
    let cut = "é".repeat(64);
    assert_eq!(
        said(CallerKind::Person, &[&drafts, &long]),
        format!("Not allowed by the row policies of your role: \"drafts only\", \"{cut}…\".")
    );
    // Issue #754: a visitor never learns the names of the policies, which are the administrator's own text.
    let own = own();
    let either = rule("published", json!({"status": {"_eq": "published"}}));
    for rules in [vec![&drafts, &either], vec![&drafts, &own], vec![]] {
        assert_eq!(
            said(CallerKind::Anonymous, &rules),
            "not a reason: Forbidden"
        );
    }
    // A refused field is in quotes too, and is no policy.
    let field = "You don't have permission to use field \"bio\" in \"authors\".";
    assert!(!names_a_policy(field));
}

#[test]
fn without_a_rule_of_the_caller_the_refusal_stays_plain() {
    assert_eq!(
        said(CallerKind::Token, &[]),
        "Not allowed by the row policies."
    );
    assert_eq!(
        said(CallerKind::Internal, &[&own()]),
        "Not allowed by the row policies."
    );
}

#[test]
fn the_verb_follows_the_privilege() {
    assert_eq!(
        (verb("insert"), verb("update"), verb("delete")),
        ("add", "change", "remove")
    );
    // A word that is no privilege is said as it is (issue #754: the verbs come from the registry).
    assert_eq!(verb("publish"), "publish");
}

/// A grant of `effect` to `role` on `collection` for `privilege`.
fn grant(role: &str, collection: &str, privilege: &str, effect: &str) -> Grant {
    Grant {
        id: 0,
        role_id: role.into(),
        collection: collection.into(),
        privilege: privilege.into(),
        effect: effect.into(),
        columns: None,
        presets: None,
    }
}

/// A snapshot of files whose rules are `rules`, with an allow grant for each `(role, collection, privilege)` in `allowed` and a deny
/// for the "blocked" role.
async fn access(rules: Vec<RowPolicy>, allowed: &[(&str, &str, &str)]) -> (Access, Snapshot) {
    let mut grants: Vec<Grant> = allowed
        .iter()
        .map(|(r, c, p)| grant(r, c, p, "allow"))
        .collect();
    grants.push(grant("blocked", "files", "update", "deny"));
    let snap = Snapshot {
        collections: vec![Collection {
            collection: "files".into(),
            ..Default::default()
        }],
        grants,
        row_policies: rules,
        ..Default::default()
    };
    let Ok(a) = Access::build(snap.clone()).await else {
        panic!("the engine did not build");
    };
    (a, snap)
}

/// A token of the author role that also holds the "reviewer" and "blocked" roles.
fn author_token() -> Caller {
    Caller {
        token: Some("t".into()),
        roles: vec!["author".into(), "reviewer".into(), "blocked".into()],
        ..Caller::anon()
    }
}

/// The rules a refusal is built from: only those of the collection and the privilege of the write, whose grants the caller holds (its
/// own role's and the public role's, issue #576), and only under an allow grant of their role, for only those are in force (issue #754);
/// every other rule is left out.
#[tokio::test]
async fn the_rules_of_a_refusal_are_those_of_the_write_and_the_caller() {
    let at = |id: i64, role: &str, collection: &str, privilege: &str| RowPolicy {
        id,
        role_id: role.into(),
        collection: collection.into(),
        privilege: privilege.into(),
        ..own()
    };
    let rules = vec![
        at(1, "author", "files", "update"),
        at(2, "author", "files", "insert"),
        at(3, "author", "articles", "update"),
        at(4, "editor", "files", "update"),
        at(5, ANON_ROLE, "files", "update"),
        at(6, ANON_ROLE, "files", "select"),
        at(7, "reviewer", "files", "update"),
        at(8, "blocked", "files", "update"),
        at(9, "author", "files", "delete"),
    ];
    let allowed = [
        ("author", "files", "update"),
        ("author", "files", "insert"),
        ("author", "articles", "update"),
        ("editor", "files", "update"),
        (ANON_ROLE, "files", "update"),
        (ANON_ROLE, "files", "select"),
        ("author", "articles", "delete"),
    ];
    let (a, snap) = access(rules, &allowed).await;
    let ids = |privilege: &str| -> Vec<i64> {
        policies(&a, &snap.collections[0], &author_token(), privilege)
            .iter()
            .map(|p| p.id)
            .collect()
    };
    // The public role's read rules bind every caller, its other rules only the public (issue #744).
    assert_eq!(ids("update"), vec![1]);
    assert_eq!(ids("select"), vec![6]);
    assert_eq!(ids("insert"), vec![2]);
    assert_eq!(ids("delete"), Vec::<i64>::new());
}

// The closest test is `the_rules_of_a_refusal_are_those_of_the_write_and_the_caller` above, which builds the same access; it cannot be
// extended, because it is already near 50 lines.
/// Issue #754: a rule about the signed-in person that is not in force (its role has no allow grant) did not refuse, so the caller is
/// told the name of the rule that did.
#[tokio::test]
async fn the_refusal_names_the_rule_that_refused() {
    let mine = RowPolicy {
        id: 2,
        role_id: "reviewer".into(),
        ..own()
    };
    let (a, snap) = access(vec![drafts(), mine], &[("author", "files", "update")]).await;
    let told = by_row_policies(&a, &snap.collections[0], &author_token(), "update");
    assert_eq!(
        told,
        ApiError::ForbiddenBecause(
            "Not allowed by the row policies of this token's role: \"drafts only\".".into()
        )
    );
}

// The closest test is `the_rules_of_a_refusal_are_those_of_the_write_and_the_caller` above; it reads no write, and a write of a batch carries its
// values as a row, which only this pure step turns back into what was sent (issue #734).
#[test]
fn a_write_of_a_batch_sends_its_values_and_a_column_filled_for_it_is_not_empty() {
    let w = Write {
        collection: "articles".into(),
        change: Change::Insert(None),
        row: vec![
            (
                Field::new("title", FieldType::String),
                ColumnValue::Value(json!(null).into()),
            ),
            (
                Field::new("date_created", FieldType::String),
                ColumnValue::Now,
            ),
        ],
        refs: vec![(Field::new("author", FieldType::Integer), 0)],
        audit: Audit::new_item(&Caller::anon(), "create", "articles"),
        recalc: None,
    };
    let said = Value::Object(sent(&w));
    assert_eq!(
        said,
        json!({"title": null, "date_created": true, "author": true})
    );
}
