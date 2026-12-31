//! Column grants: what they hide on a read and refuse on a write, and in which words.

use super::*;
use crate::decide::tests::grant;
use serde_json::json;

fn setup() -> (Snapshot, Collection) {
    let c = Collection {
        collection: "authors".into(),
        fields: ["id", "name", "email", "bio"]
            .iter()
            .map(|n| Field::new(n, FieldType::String))
            .collect(),
        ..Default::default()
    };
    let mut limited = grant(ANON_ROLE, "authors", "select", "allow");
    limited.columns = Some(vec!["name".into(), "bio".into()]);
    let snap = Snapshot {
        collections: vec![c.clone()],
        grants: vec![limited, grant("editor", "authors", "select", "allow")],
        ..Default::default()
    };
    (snap, c)
}

fn editor() -> Caller {
    Caller {
        user: Some("e".into()),
        roles: vec!["editor".into(), ANON_ROLE.into()],
        superuser: false,
        ip: None,
        request: None,
        token: None,
        session: None,
        two_factor_pending: false,
        agent: None,
        token_person: None,
        held: vec![],
    }
}

fn query(words: Said) -> ApiError {
    ApiError::invalid_query(words)
}

/// `refused` answers like `missing` and keeps the real reason, which names `of`.
fn is_unseen(refused: ApiResult<()>, missing: &ApiError, of: &str) {
    let refused = refused.expect_err(of);
    let reason = refused.unseen_reason().unwrap_or_default().to_string();
    let expected = ApiError::unseen::<()>(missing.clone(), reason.clone());
    assert_eq!(Err(refused), expected);
    assert!(reason.contains(of), "{reason}");
}

async fn engine(snap: Snapshot) -> Access {
    Access::build(snap).await.expect("the engine is built")
}

#[tokio::test]
async fn column_lists_hide_and_refuse_columns() {
    let (snap, c) = setup();
    let anon = Caller::anon();
    assert_eq!(
        allowed_columns(&snap, &anon, "authors", "select"),
        Some(vec!["bio".into(), "id".into(), "name".into()])
    );
    // Issue #576: a signed-in person without a grant of their own reads what the public reads, columns included.
    let person = Caller {
        user: Some("p".into()),
        roles: vec![AUTHENTICATED_ROLE.into()],
        ..Caller::anon()
    };
    assert_eq!(
        allowed_columns(&snap, &person, "authors", "select"),
        Some(vec!["bio".into(), "id".into(), "name".into()])
    );
    let seen = visible(&snap, &c, &anon, "select");
    assert!(seen.field("email").is_none() && seen.field("name").is_some());
    let by_email = Query {
        filter: Some(json!({"email": {"_eq": "x"}})),
        ..Default::default()
    };
    let access = engine(snap).await;
    let refused = check_read_columns(&access, &anon, &c, &by_email);
    is_unseen(
        refused,
        &query(unknown::filter_key("email", "authors")),
        "email",
    );
    let by_name = Query {
        sort: vec!["-name".into()],
        ..Default::default()
    };
    assert!(check_read_columns(&access, &anon, &c, &by_name).is_ok());
}

#[tokio::test]
async fn a_grant_without_columns_allows_all() {
    let (snap, c) = setup();
    // The editor also holds anon's limited grant; the unlimited one wins.
    assert_eq!(allowed_columns(&snap, &editor(), "authors", "select"), None);
    let access = engine(snap).await;
    let write = json!({"email": "x"});
    let obj = write.as_object().cloned().unwrap_or_default();
    assert!(check_write_columns(&access, &c, &Caller::anon(), "select", &obj).is_err());
    assert!(check_write_columns(&access, &c, &editor(), "select", &obj).is_ok());
    assert!(check_write_columns(&access, &c, &Caller::system(None), "update", &obj).is_ok());
}

/// The articles link to the authors; "e" is an editor, who may read every column of the authors (anyone else only name and bio).
async fn linked() -> (Access, Collection) {
    let (mut snap, _) = setup();
    let mut link = Field::new("author", FieldType::M2o);
    link.related_collection = Some("authors".into());
    let articles = Collection {
        collection: "articles".into(),
        fields: vec![Field::new("id", FieldType::Integer), link],
        ..Default::default()
    };
    snap.collections.push(articles.clone());
    snap.grants
        .push(grant(ANON_ROLE, "articles", "select", "allow"));
    snap.grants
        .push(grant("editor", "articles", "select", "allow"));
    snap.user_roles = vec![UserRole {
        user_id: "e".into(),
        role_id: "editor".into(),
    }];
    (engine(snap).await, articles)
}

/// Ported with issue #302, which replaced the sort check of issue #257 by one check of the whole query: the cases are the same.
#[tokio::test]
async fn a_sort_through_a_relation_needs_the_column_of_the_related_item() {
    let (access, articles) = linked().await;
    let sort = |key: &str| Query {
        sort: vec![key.into()],
        ..Default::default()
    };
    let check = |who: &Caller, key: &str| check_read_columns(&access, who, &articles, &sort(key));
    let anon = Caller::anon();
    let editor = access.caller_for("e");
    // Anyone may sort by a column they may read, and nobody by one they may not.
    assert!(check(&anon, "author.name").is_ok() && check(&anon, "-author.name").is_ok());
    let missing = query(unknown::sort_field("author.email"));
    is_unseen(check(&anon, "author.email"), &missing, "email");
    assert!(check(&editor, "author.email").is_ok());
    assert!(check(&Caller::system(None), "author.email").is_ok());
    // Changed with issue #1377: a field that does not exist is refused here too, in the words of a hidden one.
    for key in ["name", "nope.name", "author.nope", "id.name"] {
        assert_eq!(check(&anon, key), Err(query(unknown::sort_field(key))));
    }
}

/// Ported with issue #302, which replaced the filter check of issue #257 by one check of the whole query: the cases are the same.
#[tokio::test]
async fn a_filter_through_a_relation_needs_the_column_of_the_related_item() {
    let (access, articles) = linked().await;
    let filter = |f: &serde_json::Value| Query {
        filter: Some(f.clone()),
        ..Default::default()
    };
    let check = |who: &Caller, f: &serde_json::Value| {
        check_read_columns(&access, who, &articles, &filter(f))
    };
    let anon = Caller::anon();
    let editor = access.caller_for("e");
    let by_name = json!({"author": {"name": {"_eq": "x"}}});
    let by_email = json!({"author": {"email": {"_eq": "x"}}});
    let nested = json!({"_and": [{"_or": [by_email.clone()]}]});
    assert!(check(&anon, &by_name).is_ok());
    let missing = query(unknown::filter_key("email", "authors"));
    for bad in [&by_email, &nested] {
        is_unseen(check(&anon, bad), &missing, "email");
    }
    assert!(check(&editor, &by_email).is_ok());
    assert!(check(&Caller::system(None), &by_email).is_ok());
    // A filter on the link itself and a filter that is not an object are the database layer's.
    for other in [json!({"author": {"_eq": 1}}), json!("x")] {
        assert!(check(&anon, &other).is_ok(), "{other}");
    }
    // Changed with issue #1377: a field that does not exist is refused here too, in the words of a hidden one.
    for (other, coll) in [
        (json!({"nope": {"x": 1}}), "articles"),
        (json!({"author": {"nope": {"_eq": 1}}}), "authors"),
    ] {
        let missing = query(unknown::filter_key("nope", coll));
        assert_eq!(check(&anon, &other), Err(missing), "{other}");
    }
}

// The closest test is `a_grant_without_columns_allows_all`: whether a write is refused. This one is about the words, for each kind of field.
#[tokio::test]
async fn a_write_is_told_of_a_refused_column_only_when_the_caller_may_read_it() {
    let (mut snap, mut c) = setup();
    for (name, kind) in [("made_on", "date-created"), ("changed_on", "date-updated")] {
        let mut stamp = Field::new(name, FieldType::DateTime);
        stamp.kind = Some(kind.into());
        c.fields.push(stamp);
    }
    snap.collections = vec![c.clone()];
    snap.grants[0].columns = Some(["name", "bio", "changed_on"].map(String::from).to_vec());
    let mut update = grant(ANON_ROLE, "authors", "update", "allow");
    update.columns = Some(vec!["name".into()]);
    snap.grants.push(update);
    let anon = Caller::anon();
    let missing = |key: &str| ApiError::invalid_payload(unknown::written_field(key, "authors"));
    let open = engine(snap.clone()).await;
    let write = |access: &Access, key: &str| {
        let sent = Map::from_iter([(key.to_string(), Value::Null)]);
        check_write_columns(access, &c, &anon, "update", &sent)
    };
    // One that may be written, and one that may be read and that Headla fills in, which is left alone.
    assert_eq!(
        (write(&open, "name"), write(&open, "changed_on")),
        (Ok(()), Ok(()))
    );
    assert_eq!(write(&open, "bio"), Err(column_forbidden("bio", "authors")));
    assert_eq!(write(&open, "nope"), Err(missing("nope")));
    for unread in ["email", "made_on"] {
        is_unseen(write(&open, unread), &missing(unread), unread);
    }
    // A deny of a role takes the right to read away, whatever columns an allow names.
    let mut update = grant("editor", "authors", "update", "allow");
    update.columns = Some(vec!["name".into()]);
    snap.grants.push(update);
    snap.grants
        .push(grant("editor", "authors", "select", "deny"));
    snap.user_roles = vec![UserRole {
        user_id: "e".into(),
        role_id: "editor".into(),
    }];
    let access = engine(snap).await;
    let write = |who: &Caller, key: &str| {
        let sent = Map::from_iter([(key.to_string(), Value::Null)]);
        check_write_columns(&access, &c, who, "update", &sent)
    };
    is_unseen(
        write(&access.caller_for("e"), "bio"),
        &missing("bio"),
        "bio",
    );
    // Who may write every column is told of a missing one in the same words.
    assert_eq!(write(&Caller::system(None), "nope"), Err(missing("nope")));
}
