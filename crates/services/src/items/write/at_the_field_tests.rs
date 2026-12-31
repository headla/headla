//! `at_the_field` over a snapshot of its own (issues #317 and #576): only the row policies of the collection and the privilege of the
//! write, held by the caller, decide which empty field a refusal is said at. A write of a batch that fails is said the same way as
//! that write on its own (issue #734, see `refused_batch_tests.rs`). The batch tests of `relation_writes_tests.rs` run over a store that
//! has no row policies, so the refusal is checked here, where the policies are set up.
//!
//! Closest existing test: `authors_only_change_their_own_articles` in `crates/services/tests/items.rs`. It cannot be extended: the demo
//! data gives the insert and the update policy of the articles the same check (the author), so a policy of the other privilege or of
//! another collection would name the same field there, and it needs a database.

use super::refusal::at_the_field;
use headla_access::Access;
use headla_core::*;
use serde_json::{json, Map, Value};

pub(super) fn articles() -> Collection {
    Collection {
        collection: "articles".into(),
        fields: vec![
            Field::new("id", FieldType::Integer),
            Field::new("title", FieldType::String),
            Field::new("author", FieldType::Integer),
        ],
        ..Default::default()
    }
}

pub(super) fn policy(role: &str, collection: &str, privilege: &str, field: &str) -> RowPolicy {
    RowPolicy {
        id: 0,
        role_id: role.into(),
        collection: collection.into(),
        privilege: privilege.into(),
        name: "own".into(),
        using_expr: None,
        check_expr: Some(json!({ field: {"_eq": 1} })),
    }
}

pub(super) fn writer() -> Caller {
    Caller {
        user: Some("w".into()),
        roles: vec!["writer".into()],
        ..Caller::anon()
    }
}

pub(super) fn refused() -> ApiError {
    ApiError::ForbiddenBecause("row policies".into())
}

/// The articles with these grants and row policies; the person `w` has the role `writer`.
pub(super) fn ruled(grants: Vec<Grant>, policies: Vec<RowPolicy>) -> Snapshot {
    Snapshot {
        collections: vec![articles()],
        grants,
        row_policies: policies,
        user_roles: vec![UserRole {
            user_id: "w".into(),
            role_id: "writer".into(),
        }],
        ..Default::default()
    }
}

/// What `caller`, who may read every field, is told when a write of `privilege` with `obj` is refused under `policies`.
async fn answer(
    caller: &Caller,
    policies: Vec<RowPolicy>,
    privilege: &str,
    obj: Value,
) -> Option<ApiError> {
    let read = Grant::whole("writer", "articles", privileges::SELECT, "allow");
    answer_reading(caller, Some(read), policies, privilege, obj).await
}

/// [`answer`] for a caller who may read what the grant `read` says.
async fn answer_reading(
    caller: &Caller,
    read: Option<Grant>,
    policies: Vec<RowPolicy>,
    privilege: &str,
    obj: Value,
) -> Option<ApiError> {
    // Each policy is in force: its role holds an allow grant (issue #754).
    let written = policies.iter().map(|p| Grant {
        id: 0,
        role_id: p.role_id.clone(),
        collection: p.collection.clone(),
        privilege: p.privilege.clone(),
        effect: "allow".into(),
        columns: None,
        presets: None,
    });
    let grants = written.chain(read).collect();
    let a = Access::build(ruled(grants, policies)).await.ok()?;
    let obj: Map<String, Value> = obj.as_object().cloned().unwrap_or_default();
    Some(at_the_field(
        &a,
        &articles(),
        caller,
        privilege,
        &obj,
        refused(),
    ))
}

/// The field the refusal of the writer's write of `privilege` with `obj` is said at, under `policies` (None: it stays a 403 with a
/// reason, issue #578).
async fn said_at(policies: Vec<RowPolicy>, privilege: &str, obj: Value) -> Option<String> {
    match answer(&writer(), policies, privilege, obj).await? {
        ApiError::Invalid(list) => list.first().map(|e| e.field.clone()),
        other => {
            assert!(matches!(other, ApiError::ForbiddenBecause(_)), "{other:?}");
            None
        }
    }
}

/// Issue #578: only a person is told that a field is needed. An API token or the server's own work, held back by the same empty field,
/// gets the 403 that fits it, never a field to send.
#[tokio::test]
async fn only_a_person_is_told_at_the_field() {
    let mut own = policy("writer", "articles", "insert", "author");
    own.check_expr = Some(json!({"author": {"_eq": {"_fn": "auth.uid"}}}));
    let token = Caller {
        user: None,
        token: Some("t".into()),
        ..writer()
    };
    // The server's own work that runs under the writer's role (no person, no token).
    let internal = Caller {
        user: None,
        ..writer()
    };
    assert_eq!(internal.kind(), CallerKind::Internal);
    let person = answer(&writer(), vec![own.clone()], "insert", json!({})).await;
    assert!(
        matches!(&person, Some(ApiError::Invalid(l)) if l.first().is_some_and(|e| e.field == "author")),
        "{person:?}"
    );
    assert_eq!(
        answer(&token, vec![own.clone()], "insert", json!({})).await,
        Some(ApiError::ForbiddenBecause(
            "Not allowed by the row policies: this token's role may add only articles of the signed-in person, and an API token is \
             no person. Sign in to add your own articles."
                .into()
        ))
    );
    assert_eq!(
        answer(&internal, vec![own.clone()], "insert", json!({})).await,
        Some(ApiError::ForbiddenBecause(
            "Not allowed by the row policies.".into()
        ))
    );
    // Issue #799: a change the database refused passed the USING (the article is the person's) and failed the CHECK on its new
    // values, so the person is told the change must keep it theirs, never that it is not theirs.
    own.privilege = "update".into();
    assert_eq!(
        answer(&writer(), vec![own], "update", json!({"author": 2})).await,
        Some(ApiError::ForbiddenBecause(
            "Not allowed by the row policies: your role may change articles only in a way that keeps them yours.".into()
        ))
    );
}

#[tokio::test]
async fn only_the_policies_of_the_write_say_which_field_is_needed() {
    let mine = policy("writer", "articles", "insert", "author");
    assert_eq!(
        said_at(vec![mine.clone()], "insert", json!({"title": "t"})).await,
        Some("author".into())
    );
    // A policy of another privilege looks at another write: the update's check on the title says nothing of an insert.
    let other_privilege = policy("writer", "articles", "update", "title");
    assert_eq!(
        said_at(
            vec![other_privilege, mine.clone()],
            "insert",
            json!({"author": 1})
        )
        .await,
        None
    );
    // A policy of another collection, even on a field of the same name, looks at that collection's items.
    let other_collection = policy("writer", "authors", "insert", "author");
    assert_eq!(
        said_at(vec![other_collection], "insert", json!({})).await,
        None
    );
    // Another role's policy does not bind the writer, nor does the public role's: everyone holds only its read grants
    // (issues #576, #744).
    let editor = policy("editor", "articles", "insert", "author");
    assert_eq!(said_at(vec![editor], "insert", json!({})).await, None);
    let public = policy(ANON_ROLE, "articles", "insert", "author");
    assert_eq!(said_at(vec![public], "insert", json!({})).await, None);
    // A change says a field is needed only when it sets it to nothing.
    let update = policy("writer", "articles", "update", "author");
    assert_eq!(
        said_at(vec![update.clone()], "update", json!({"title": "t"})).await,
        None
    );
    assert_eq!(
        said_at(vec![update], "update", json!({"author": null})).await,
        Some("author".into())
    );
}

/// Issue #1460: a refusal never names a field the caller may not read. It is skipped, so the next field the caller may read is said, and
/// without one the general refusal is.
#[tokio::test]
async fn a_field_the_caller_may_not_read_is_never_said() {
    let mut both = policy("writer", "articles", "insert", "author");
    both.check_expr = Some(json!({"author": {"_eq": 1}, "title": {"_eq": "t"}}));
    let ruled = r#"Not allowed by the row policies of your role: "own"."#;
    let only = |columns: &[&str]| {
        let mut read = Grant::whole("writer", "articles", privileges::SELECT, "allow");
        read.columns = Some(columns.iter().map(ToString::to_string).collect());
        Some(read)
    };
    for (read, said) in [
        (only(&["author"]), Ok("author")),
        (only(&["title"]), Ok("title")),
        (only(&["id"]), Err(ruled)),
        (None, Err(ruled)),
    ] {
        let rules = vec![both.clone()];
        let told = answer_reading(&writer(), read, rules, "insert", json!({})).await;
        match (&told, said) {
            (Some(ApiError::Invalid(l)), Ok(field)) => assert_eq!(l[0].field, field),
            (Some(ApiError::ForbiddenBecause(why)), Err(general)) => assert_eq!(why, general),
            _ => panic!("{told:?}, not {said:?}"),
        }
    }
}

// The closest test is the one above, on the names of a collection whose titles are short (issue #1794).
#[tokio::test]
async fn a_refusal_cuts_the_titles_of_the_collection_and_the_field() {
    let mut long = articles();
    long.label = Some("é".repeat(1000));
    long.fields[2].label = Some("ü".repeat(1000));
    let write = Grant::whole("writer", "articles", "insert", "allow");
    let read = Grant::whole("writer", "articles", privileges::SELECT, "allow");
    let mut own = policy("writer", "articles", "insert", "author");
    own.check_expr = Some(json!({"author": {"_eq": {"_fn": "auth.uid"}}}));
    let built = Access::build(ruled(vec![write, read], vec![own])).await;
    let a = built.unwrap_or_else(|_| panic!("the engine did not build"));
    let (c, f) = ("é".repeat(64), "ü".repeat(64));
    let said = |author: Value| {
        let sent = Map::from_iter([("author".to_string(), author)]);
        at_the_field(&a, &long, &writer(), "insert", &sent, refused()).public_message()
    };
    let needed = format!("{f}… is needed: your role can only save {c}… that are yours.");
    assert_eq!(said(Value::Null), needed);
    let refused =
        format!("Not allowed by the row policies: your role may add only {c}… that are yours.");
    assert_eq!(said(json!(2)), refused);
}

#[tokio::test]
async fn a_refusal_of_another_kind_is_left_as_it_is() {
    let snap = Snapshot {
        collections: vec![articles()],
        row_policies: vec![policy("writer", "articles", "insert", "author")],
        ..Default::default()
    };
    let Ok(a) = Access::build(snap).await else {
        panic!("the engine did not build");
    };
    let left = at_the_field(
        &a,
        &articles(),
        &writer(),
        "insert",
        &Map::new(),
        ApiError::Forbidden,
    );
    assert_eq!(left, ApiError::Forbidden);
}
