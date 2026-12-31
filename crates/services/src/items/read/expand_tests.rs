//! The deep read in the item service (issue #198): which fields are picked, relations expanded one batched read for each
//! level through the ordinary item read, the grants and column grants of the caller applied to every target, and the depth
//! limit. The service runs over the in-memory fakes; the real SQL path is `tests/queries.rs` and `tests/relation_kinds.rs`.

use super::super::fixture_tests::{articles_and_authors, collection};
use super::wanted;
use crate::testing::{grant, role, services, Fakes};
use crate::Services;
use headla_core::*;
use serde_json::{json, Value};

fn snap(grants: Vec<Grant>) -> Snapshot {
    Snapshot {
        collections: [
            articles_and_authors("secret"),
            vec![Collection {
                is_single: true,
                ..collection("site", vec![Field::new("name", FieldType::String)])
            }],
        ]
        .concat(),
        roles: vec![role(ANON_ROLE, false)],
        grants,
        ..Default::default()
    }
}

fn open_grants() -> Vec<Grant> {
    ["articles", "authors", "site"]
        .iter()
        .map(|c| grant(ANON_ROLE, c, "select", "allow"))
        .collect()
}

/// A service over fakes that hold two authors (the second is the boss of the first) and three articles.
async fn world(grants: Vec<Grant>) -> (Services, Fakes) {
    let (s, f) = services(snap(grants));
    let sys = Caller::system(None);
    s.items
        .create("authors", &json!({"name": "Boss", "secret": "b"}), &sys)
        .await
        .ok();
    s.items
        .create(
            "authors",
            &json!({"name": "Mara", "secret": "m", "boss": 1}),
            &sys,
        )
        .await
        .ok();
    for (title, author) in [("A", 2), ("B", 2), ("C", 1)] {
        s.items
            .create("articles", &json!({"title": title, "author": author}), &sys)
            .await
            .ok();
    }
    // The reads a test counts are its own, not those of the links that made the world.
    f.items
        .target_reads
        .lock()
        .map(|mut r| r.clear())
        .unwrap_or_default();
    (s, f)
}

fn fields(list: &str) -> Query {
    Query {
        fields: list.split(',').map(String::from).collect(),
        ..Query::default()
    }
}

async fn get(s: &Services, coll: &str, id: i64, q: &Query) -> Value {
    s.items
        .get(coll, Key::from(id), q, &Caller::anon())
        .await
        .unwrap_or(Value::Null)
}

#[test]
fn field_lists_are_split() {
    let w = wanted(&[
        "title".into(),
        "author.name".into(),
        "author.id".into(),
        "*.x".into(),
    ]);
    assert!(w.all);
    assert_eq!(w.picked, vec!["title"]);
    assert_eq!(
        w.nested,
        vec![(
            "author".to_string(),
            vec!["name".to_string(), "id".to_string()]
        )]
    );
}

#[tokio::test]
async fn a_relation_is_expanded_to_the_fields_asked_for() {
    let (s, _f) = world(open_grants()).await;
    let one = get(&s, "articles", 1, &fields("title,author.name")).await;
    assert_eq!(one, json!({"title": "A", "author": {"name": "Mara"}}));
    let star = get(&s, "articles", 3, &fields("*,author.*")).await;
    assert_eq!(star["title"], "C");
    assert_eq!(star["author"]["name"], "Boss");
    assert_eq!(
        star["author"]["boss"],
        Value::Null,
        "an unexpanded relation holds its key, here none"
    );
    let plain = get(&s, "articles", 1, &fields("*")).await;
    assert_eq!(
        plain["author"],
        json!(2),
        "without a nested field the key stays"
    );
}

#[tokio::test]
async fn the_targets_of_all_the_rows_are_read_in_one_batch() {
    let (s, f) = world(open_grants()).await;
    let list = s
        .items
        .list("articles", &fields("title,author.name"), &Caller::anon())
        .await;
    let (data, _) = list.unwrap_or_default();
    let names: Vec<&str> = data
        .as_array()
        .map(|a| {
            a.iter()
                .filter_map(|r| r["author"]["name"].as_str())
                .collect()
        })
        .unwrap_or_default();
    assert_eq!(names, vec!["Mara", "Mara", "Boss"]);
    let reads = f
        .items
        .target_reads
        .lock()
        .map(|r| r.clone())
        .unwrap_or_default();
    assert_eq!(
        reads,
        vec!["authors [1, 2]"],
        "one read for three rows, each key once"
    );
}

#[tokio::test]
async fn a_nested_path_is_expanded_level_by_level_and_stops_at_the_depth_limit() {
    let (s, _f) = world(open_grants()).await;
    let deep = get(&s, "articles", 1, &fields("title,author.boss.name")).await;
    assert_eq!(deep["author"]["boss"]["name"], "Boss");
    // Chasing the boss of the boss, past the limit, leaves the key where the limit was reached.
    let path = format!("author{}", ".boss".repeat(MAX_RELATION_DEPTH + 2));
    let q = fields(&format!("{path}.name"));
    let cut = get(&s, "articles", 1, &q).await;
    assert!(cut.get("author").is_some());
    // With a boss who is their own boss the path never ends by itself: it stops after as many relations as the limit says.
    let own = json!({"boss": 1});
    let system = Caller::system(None);
    let changed = s.items.update("authors", Key::from(1), &own, &system).await;
    changed.unwrap();
    let article = get(&s, "articles", 3, &q).await;
    let mut last = &article["author"];
    let mut relations = 1;
    while let Some(boss) = last.get("boss") {
        (last, relations) = (boss, relations + 1);
    }
    assert_eq!((relations, last), (MAX_RELATION_DEPTH, &json!({})));
}

#[tokio::test]
async fn a_target_the_caller_may_not_read_is_empty() {
    let grants = vec![grant(ANON_ROLE, "articles", "select", "allow")];
    let (s, f) = world(grants).await;
    let one = get(&s, "articles", 1, &fields("title,author.name")).await;
    assert_eq!(one, json!({"title": "A", "author": null}));
    let reads = f.items.target_reads.lock().map(|r| r.len()).unwrap_or(9);
    assert_eq!(
        reads, 0,
        "a collection that may not be read is not even asked for"
    );
}

#[tokio::test]
async fn column_grants_of_the_target_apply_to_what_is_expanded() {
    let mut name_only = grant(ANON_ROLE, "authors", "select", "allow");
    name_only.columns = Some(vec!["name".into()]);
    let grants = vec![grant(ANON_ROLE, "articles", "select", "allow"), name_only];
    let (s, _f) = world(grants).await;
    let one = get(&s, "articles", 1, &fields("*,author.*")).await;
    assert_eq!(one["author"], json!({"id": 2, "name": "Mara"}));
}

#[tokio::test]
async fn the_fields_of_the_source_are_trimmed_to_the_columns_the_caller_may_read() {
    let mut titles = grant(ANON_ROLE, "articles", "select", "allow");
    titles.columns = Some(vec!["title".into()]);
    let (s, _f) = world(vec![titles]).await;
    let list = s
        .items
        .list("articles", &fields("*"), &Caller::anon())
        .await;
    let (data, _) = list.unwrap_or_default();
    assert_eq!(data[0], json!({"id": 1, "title": "A"}));
}

#[tokio::test]
async fn a_single_item_collection_without_an_item_gives_its_defaults() {
    let (s, _f) = world(open_grants()).await;
    let (data, _) = s
        .items
        .list("site", &Query::default(), &Caller::anon())
        .await
        .unwrap_or_default();
    assert_eq!(data, json!({"id": null, "name": null}));
}
