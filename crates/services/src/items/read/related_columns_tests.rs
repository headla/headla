//! A query may not reach a column of a related collection that the caller cannot read (issue #302): not in a filter that goes through a
//! relation, not in `sort`, not in `aggregate`, at any depth. The answer is the one of a column that does not
//! exist, as for an unreadable field of the collection itself (issue #1377).
//!
//! The closest test is `column_grants_of_the_target_apply_to_what_is_expanded` (`expand_tests.rs`), which sets up the same articles,
//! authors and column grant. It cannot be extended: that file is at the line limit with its own tests. Both build their articles and
//! authors with `fixture_tests.rs` (issue #533).

use super::fixture_tests::articles_and_authors;
use crate::testing::{grant, role, services};
use headla_core::*;
use serde_json::{json, Value};

/// Articles link to authors, and an author has a boss who is an author: two levels of relation.
fn snap(grants: Vec<Grant>) -> Snapshot {
    Snapshot {
        collections: articles_and_authors("email"),
        roles: vec![role(ANON_ROLE, false)],
        grants,
        ..Default::default()
    }
}

/// Articles may be read; authors only by name (and id), or not at all.
fn grants(authors: Option<Vec<&str>>) -> Vec<Grant> {
    let mut all = vec![grant(ANON_ROLE, "articles", "select", "allow")];
    if let Some(cols) = authors {
        let mut g = grant(ANON_ROLE, "authors", "select", "allow");
        g.columns = Some(cols.into_iter().map(String::from).collect());
        all.push(g);
    }
    all
}

async fn ask(authors: Option<Vec<&str>>, q: Query) -> ApiResult<(Value, Value)> {
    let (s, _f) = services(snap(grants(authors)));
    s.items.list("articles", &q, &Caller::anon()).await
}

/// Refused as a column that does not exist (issue #1377: until then the answer was a 403).
fn forbidden(r: &ApiResult<(Value, Value)>) -> bool {
    matches!(r, Err(e) if e.unseen_reason().is_some() && e.status() == 400)
}

fn filter(f: Value) -> Query {
    Query {
        filter: Some(f),
        ..Query::default()
    }
}

#[tokio::test]
async fn a_filter_through_a_relation_is_refused_for_a_column_that_may_not_be_read() {
    let name_only = || Some(vec!["name"]);
    let by_email = json!({"author": {"email": {"_eq": "mara@example.com"}}});
    let r = ask(name_only(), filter(by_email.clone())).await;
    assert!(forbidden(&r), "{r:?}");
    let r = ask(name_only(), filter(json!({"_or": [by_email.clone()]}))).await;
    assert!(forbidden(&r), "a filter inside _or is checked too: {r:?}");
    let two = json!({"author": {"boss": {"email": {"_eq": "x"}}}});
    let r = ask(name_only(), filter(two)).await;
    assert!(forbidden(&r), "the second level is checked too: {r:?}");
    let r = ask(None, filter(json!({"author": {"name": {"_eq": "x"}}}))).await;
    assert!(
        forbidden(&r),
        "a related collection the caller may not read at all: {r:?}"
    );
    let allowed = ask(
        name_only(),
        filter(json!({"author": {"name": {"_eq": "x"}}})),
    )
    .await;
    assert!(
        !forbidden(&allowed),
        "a readable column still works: {allowed:?}"
    );
}

#[tokio::test]
async fn sort_and_aggregate_through_a_relation_are_refused_for_a_column_that_may_not_be_read() {
    let sort = |s: &str| Query {
        sort: vec![s.into()],
        ..Query::default()
    };
    let r = ask(Some(vec!["name"]), sort("author.email")).await;
    assert!(forbidden(&r), "{r:?}");
    let r = ask(Some(vec!["name"]), sort("-author.boss.email")).await;
    assert!(forbidden(&r), "descending and two levels: {r:?}");
    let sum = Query {
        aggregate: vec![("max".into(), "author.email".into())],
        ..Query::default()
    };
    let r = ask(Some(vec!["name"]), sum).await;
    assert!(forbidden(&r), "{r:?}");
}

#[tokio::test]
async fn a_search_does_not_reach_the_related_collection() {
    let q = Query {
        search: Some("mara@example.com".into()),
        ..Query::default()
    };
    let r = ask(Some(vec!["name"]), q).await;
    let (data, _) = r.unwrap_or_default();
    assert_eq!(
        data,
        json!([]),
        "a search reads the columns of the collection only"
    );
}
