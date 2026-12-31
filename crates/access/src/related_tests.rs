//! The column check through relations: every level of a filter, a sort path and an aggregate path, and the collections on the way.

use super::*;
use crate::check_read_columns;
use crate::decide::tests::grant;
use serde_json::json;

fn relation(name: &str, to: &str) -> Field {
    Field {
        related_collection: Some(to.into()),
        ..Field::new(name, FieldType::M2o)
    }
}

async fn world(
    authors_columns: Option<Vec<&str>>,
    readable_authors: bool,
) -> Option<(Access, Collection)> {
    let articles = Collection {
        collection: "articles".into(),
        fields: vec![
            Field::new("id", FieldType::Integer),
            Field::new("title", FieldType::String),
            relation("author", "authors"),
        ],
        ..Default::default()
    };
    let authors = Collection {
        collection: "authors".into(),
        fields: vec![
            Field::new("id", FieldType::Integer),
            Field::new("name", FieldType::String),
            Field::new("email", FieldType::String),
            relation("boss", "authors"),
        ],
        ..Default::default()
    };
    let mut grants = vec![grant(ANON_ROLE, "articles", "select", "allow")];
    if readable_authors {
        let mut g = grant(ANON_ROLE, "authors", "select", "allow");
        g.columns = authors_columns.map(|c| c.into_iter().map(String::from).collect());
        grants.push(g);
    }
    let snap = Snapshot {
        collections: vec![articles.clone(), authors],
        grants,
        ..Default::default()
    };
    let access = Access::build(snap).await.ok()?;
    Some((access, articles))
}

fn run(w: &(Access, Collection), q: &Query) -> ApiResult<()> {
    check_read_columns(&w.0, &Caller::anon(), &w.1, q)
}

fn filtered(f: Value) -> Query {
    Query {
        filter: Some(f),
        ..Default::default()
    }
}

#[tokio::test]
async fn only_the_columns_that_may_be_read_are_open_at_every_level_of_a_filter() {
    let Some(w) = world(Some(vec!["name", "boss"]), true).await else {
        panic!("the engine did not build");
    };
    assert!(run(&w, &filtered(json!({"author": {"name": {"_eq": "x"}}}))).is_ok());
    assert!(run(
        &w,
        &filtered(json!({"author": {"boss": {"name": {"_eq": "x"}}}}))
    )
    .is_ok());
    assert!(run(&w, &filtered(json!({"title": {"_eq": "x"}, "author": 1}))).is_ok());
    for refused in [
        json!({"author": {"email": {"_eq": "x"}}}),
        json!({"_and": [{"title": "x"}, {"author": {"email": {"_eq": "x"}}}]}),
        json!({"author": {"boss": {"email": {"_eq": "x"}}}}),
    ] {
        let r = run(&w, &filtered(refused.clone()));
        assert!(
            matches!(&r, Err(e) if e.unseen_reason().is_some()),
            "{refused}: {r:?}"
        );
        let missing = unknown::filter_key("email", "authors").to_string();
        assert_eq!(r.map_err(|e| e.to_string()), Err(missing), "{refused}");
    }
}

#[tokio::test]
async fn a_sort_or_aggregate_path_is_checked_and_a_collection_that_may_not_be_read_blocks_the_way()
{
    let Some(w) = world(Some(vec!["name"]), true).await else {
        panic!("the engine did not build");
    };
    let sort = |s: &str| Query {
        sort: vec![s.into()],
        ..Default::default()
    };
    assert!(run(&w, &sort("-author.name")).is_ok() && run(&w, &sort("title")).is_ok());
    let answer = |r: ApiResult<()>| r.map_err(|e| (e.to_string(), e.unseen_reason().is_some()));
    let hidden = |words: Said| Err((words.to_string(), true));
    let by_email = answer(run(&w, &sort("author.email")));
    assert_eq!(by_email, hidden(unknown::sort_field("author.email")));
    let count = Query {
        aggregate: vec![("count".into(), "*".into())],
        ..Default::default()
    };
    assert!(run(&w, &count).is_ok());
    let sum = Query {
        aggregate: vec![("sum".into(), "author.email".into())],
        ..Default::default()
    };
    let of_email = answer(run(&w, &sum));
    assert_eq!(of_email, hidden(unknown::aggregate_field("author.email")));
    let Some(closed) = world(None, false).await else {
        panic!("the engine did not build");
    };
    // The link then leads nowhere, and no answer names the collection (issue #1377).
    let by_id = answer(run(
        &closed,
        &filtered(json!({"author": {"_eq": 1, "id": 1}})),
    ));
    assert_eq!(by_id, hidden(unknown::filter_operator("id")));
    let by_key = answer(run(&closed, &filtered(json!({"author": {"_eq": 1}}))));
    assert_eq!(by_key, hidden(ApiError::Forbidden.to_string().into()));
    let by_name = answer(run(&closed, &sort("author.name")));
    assert_eq!(by_name, hidden(unknown::sort_field("author.name")));
}

// The closest test is `only_the_columns_that_may_be_read_are_open_at_every_level_of_a_filter`, which goes two levels deep; this one is about
// where the check ends: what is nested deeper is refused by the database layer, whatever it names.
#[tokio::test]
async fn the_check_goes_as_deep_as_a_query_may_and_no_deeper() {
    let Some(w) = world(Some(vec!["name", "boss"]), true).await else {
        panic!("the engine did not build");
    };
    // `author`, then `boss` again and again, then the hidden `email`: `names` names in all.
    let refused = |q: Query| run(&w, &q).is_err_and(|e| e.unseen_reason().is_some());
    let sort = |names: usize| {
        let key = format!("author.{}email", "boss.".repeat(names - 2));
        refused(Query {
            sort: vec![key],
            ..Default::default()
        })
    };
    assert_eq!((sort(7), sort(8)), (true, false));
    let filter = |names: usize| {
        let by_email = json!({"email": {"_eq": "x"}});
        let nested = (2..names).fold(by_email, |inner, _| json!({ "boss": inner }));
        refused(filtered(json!({ "author": nested })))
    };
    assert_eq!((filter(6), filter(7)), (true, false));
}
