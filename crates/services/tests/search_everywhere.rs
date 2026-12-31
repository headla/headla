//! The project-wide search against PostgreSQL (issue #29): every collection the caller may read, its best hits first with a line of the text where
//! another field matched, and nothing the caller may not see: a collection without a grant, a column without one, a row a row policy hides.
// Closest tests: `search.rs` (one list) and `search_permissions.rs` (what a caller cannot read); this is another entry point (`SearchService`),
// and both files would pass 300 lines with these cases.

mod search_helpers;

use headla_core::search::everywhere::Group;
use headla_core::Caller;
use headla_services::FieldPatch;
use headla_testkit::{with_env, Env};
use search_helpers::{docs_as_admin, reader_with};
use serde_json::json;

async fn everywhere(env: &Env, who: &Caller, input: &str, per: usize) -> Vec<Group> {
    env.services
        .search
        .everywhere(input, None, per, who)
        .await
        .unwrap()
}

/// The group of `docs`: (matching, the keys of the hits).
fn docs_of(groups: &[Group]) -> Option<(i64, Vec<i64>)> {
    let g = groups.iter().find(|g| g.collection == "docs")?;
    Some((
        g.matching,
        g.hits.iter().filter_map(|h| h.key.as_i64()).collect(),
    ))
}

/// Issue #292: the locale reaches the read of each collection, so a day with the year last is read in its order (merge gate:
/// dropping it from the query of a group went unseen).
async fn a_day_is_read_in_the_order_of_the_locale(env: &Env, admin: &Caller) {
    let search = &env.services.search;
    let us = search
        .everywhere("11/29/2026", Some("en-US"), 5, admin)
        .await;
    assert_eq!(
        us.map(|g| docs_of(&g)).ok(),
        Some(Some((1, vec![1]))),
        "a day in the order of en-US"
    );
    assert!(
        docs_of(&everywhere(env, admin, "11/29/2026", 5).await).is_none(),
        "no locale: the order is not known, so no day is read"
    );
}

#[tokio::test]
async fn every_collection_is_searched_its_best_hits_first_with_a_line_where_another_field_matched()
{
    with_env(true, |env| async move {
        let admin = docs_as_admin(&env).await;
        let found = everywhere(&env, &admin, "answer", 5).await;
        let docs = found.iter().find(|g| g.collection == "docs").cloned();
        let hit = docs.map(|g| g.hits).unwrap_or_default();
        assert_eq!(hit.len(), 1, "{found:?}");
        assert_eq!(hit[0].key, json!(2));
        assert_eq!(hit[0].title, "Content that is headless");
        assert_eq!(hit[0].snippet.as_deref(), Some("the answer is 42 today"));
        assert_eq!(
            docs_of(&everywhere(&env, &admin, "42", 5).await),
            Some((2, vec![2, 1])),
            "ranked"
        );
        assert_eq!(
            docs_of(&everywhere(&env, &admin, "42", 1).await),
            Some((2, vec![2])),
            "the limit, and how many in all"
        );
        assert!(
            docs_of(&everywhere(&env, &admin, "42", 0).await).is_none(),
            "items match but none is asked for: no group without a hit to show"
        );
        let titles = everywhere(&env, &admin, "headless", 5).await;
        assert!(
            titles.iter().all(|g| g.matching > 0 && !g.hits.is_empty()),
            "only collections that have a hit: {titles:?}"
        );
        assert!(
            everywhere(&env, &admin, "  ", 5).await.is_empty(),
            "nothing typed, nothing found"
        );
        assert!(everywhere(&env, &admin, "zebra-nowhere", 5)
            .await
            .is_empty());
        a_day_is_read_in_the_order_of_the_locale(&env, &admin).await;
        // A hidden field a person switched the search back on for is matched, so its line shows why the hit was found.
        let hidden_on = FieldPatch {
            hidden: Some(true),
            searchable: Some(true),
            ..FieldPatch::default()
        };
        let schema = &env.services.schema;
        schema
            .update_field("docs", "note", &hidden_on, &admin)
            .await
            .unwrap();
        let hidden = everywhere(&env, &admin, "answer", 5).await;
        let line = docs_of_hits(&hidden)
            .first()
            .and_then(|h| h.snippet.clone());
        assert_eq!(
            line.as_deref(),
            Some("the answer is 42 today"),
            "{hidden:?}"
        );
    })
    .await;
}

/// The hits of `docs`.
fn docs_of_hits(groups: &[Group]) -> Vec<headla_core::search::everywhere::Hit> {
    groups
        .iter()
        .find(|g| g.collection == "docs")
        .map(|g| g.hits.clone())
        .unwrap_or_default()
}

#[tokio::test]
async fn a_caller_finds_only_what_they_may_read_columns_and_rows_included() {
    with_env(true, |env| async move {
        let admin = docs_as_admin(&env).await;
        let titles = Some(vec!["id".to_string(), "title".to_string()]);
        let (role, reader) = reader_with(&env, &admin, &[("docs", titles)]).await;
        let found = everywhere(&env, &reader, "headless", 5).await;
        assert_eq!(found.iter().map(|g| g.collection.as_str()).collect::<Vec<_>>(), ["docs"], "no other collection");
        assert_eq!(docs_of(&found), Some((2, vec![1, 2])));
        assert!(everywhere(&env, &reader, "answer", 5).await.is_empty(), "a column they may not read is not matched");
        let policy = json!({"role": role, "collection": "docs", "privilege": "select", "name": "not two", "using": {"id": {"_neq": 2}}});
        env.services.roles.save_row_policy(None, &policy, &admin).await.unwrap();
        assert_eq!(docs_of(&everywhere(&env, &reader, "headless", 5).await), Some((1, vec![1])), "a row the policy hides");
        let nothing = Caller::anon();
        assert!(everywhere(&env, &nothing, "headless", 5).await.is_empty(), "no grant, nothing found");
        // A collection whose read fails is left out, and the others are still searched (review round 3 of #29).
        sqlx::query("ALTER TABLE articles RENAME TO articles_gone").execute(&env.db.pool).await.unwrap();
        let rest = env.services.search.everywhere("headless", None, 5, &admin).await.map(|g| docs_of(&g));
        assert_eq!(rest.ok(), Some(Some((2, vec![1, 2]))), "one broken collection does not fail the search");
    })
    .await;
}

/// Issue #1731: the best hits of a collection whose texts are too long for one read are still found. The closest test is
/// `every_collection_is_searched_its_best_hits_first_with_a_line_where_another_field_matched`; it cannot be extended, because it is as long
/// as a test may be.
#[tokio::test]
async fn hits_with_long_texts_are_found_and_there_are_fewer_of_them() {
    with_env(true, |env| async move {
        let admin = docs_as_admin(&env).await;
        // Seven notes of 10 MB: twenty hits and ten are refused, five are 50 MB.
        let sql = format!(
            "INSERT INTO \"{}\".docs (title, note) SELECT 'Lengthy', repeat('x', 10000000) FROM generate_series(1, 7)",
            env.schema
        );
        let done = sqlx::query(sqlx::AssertSqlSafe(sql)).execute(&env.db.pool);
        done.await.unwrap();
        let limit = std::time::Duration::from_secs(60);
        let search = everywhere(&env, &admin, "lengthy", 20);
        let found = tokio::time::timeout(limit, search).await.unwrap();
        assert_eq!(docs_of(&found), Some((7, (5..=9).collect())));
    })
    .await;
}
