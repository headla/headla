//! The search box of a list against PostgreSQL (issue #105): several words, each in some field; a UUID, a number, a day and yes or no found by what they
//! are; and fields switched off never matched.

mod search_helpers;

use headla_core::{Caller, Key, Query};
use headla_services::FieldPatch;
use headla_testkit::{with_env, Env};
use search_helpers::{docs_as_admin, found, A, B};
use serde_json::{json, Value};

#[tokio::test]
async fn every_word_has_to_match_some_field_and_a_quoted_phrase_has_to_match_as_it_is() {
    with_env(true, |env| async move {
        let admin = docs_as_admin(&env).await;
        assert_eq!(
            found(&env, &admin, "docs", "headless content").await,
            [1, 2],
            "the words apart, in any order"
        );
        assert_eq!(
            found(&env, &admin, "docs", "content headless").await,
            [1, 2]
        );
        assert_eq!(
            found(&env, &admin, "docs", "headless zebra").await,
            Vec::<i64>::new(),
            "every word has to be found"
        );
        assert_eq!(
            found(&env, &admin, "docs", "\"headless content\"").await,
            [1],
            "a phrase is found as it is"
        );
        assert_eq!(
            found(&env, &admin, "docs", "\"content headless\"").await,
            Vec::<i64>::new()
        );
        assert_eq!(
            found(&env, &admin, "docs", "headless 42 true").await,
            [1],
            "a word, a number and a yes in different fields"
        );
        assert_eq!(
            found(&env, &admin, "docs", "").await.len(),
            4,
            "nothing typed finds everything"
        );
        assert_eq!(found(&env, &admin, "docs", "   ").await.len(), 4);
    })
    .await;
}

#[tokio::test]
async fn a_uuid_a_number_a_day_and_yes_or_no_are_found_by_what_they_are() {
    with_env(true, |env| async move {
        let admin = docs_as_admin(&env).await;
        assert_eq!(found(&env, &admin, "docs", A).await, [1], "the UUID column");
        assert_eq!(
            found(&env, &admin, "docs", &A.to_uppercase()).await,
            [1],
            "in any case"
        );
        assert_eq!(
            found(&env, &admin, "docs", B).await,
            [1, 3],
            "the UUID column of one row and the text that has it in another"
        );
        assert_eq!(
            found(&env, &admin, "docs", "42").await,
            [1, 2],
            "the number column and the text that has the number"
        );
        assert_eq!(
            found(&env, &admin, "docs", "19.99").await,
            [1],
            "a decimal column, exactly"
        );
        assert_eq!(
            found(&env, &admin, "docs", "2026-11-29").await,
            [1],
            "the whole day, whatever the time"
        );
        assert_eq!(
            found(&env, &admin, "docs", "29.11.2026").await,
            [1],
            "a day written another way"
        );
        assert_eq!(found(&env, &admin, "docs", "2026-11-30").await, [2]);
        assert_eq!(
            found(&env, &admin, "docs", "2026-12-01").await,
            Vec::<i64>::new()
        );
        assert_eq!(
            found(&env, &admin, "docs", "yes").await,
            [1],
            "a boolean column"
        );
        assert_eq!(found(&env, &admin, "docs", "no").await, [2, 3, 4]);
        assert_eq!(
            found(&env, &admin, "docs", "%").await,
            [4],
            "a LIKE character means itself"
        );
        assert_eq!(found(&env, &admin, "docs", "_").await, [4]);
    })
    .await;
}

#[tokio::test]
async fn a_field_that_is_switched_off_is_never_matched_and_json_is_off_by_default() {
    with_env(true, |env| async move {
        let admin = docs_as_admin(&env).await;
        assert_eq!(
            found(&env, &admin, "docs", "sesame").await,
            Vec::<i64>::new(),
            "the field is switched off"
        );
        assert_eq!(
            found(&env, &admin, "docs", "rustacean").await,
            Vec::<i64>::new(),
            "JSON is off unless it is switched on"
        );
        let fields = env.services.schema.find("docs").await.unwrap().fields;
        let on: Vec<(String, bool)> = fields
            .iter()
            .filter(|f| f.has_column() && !f.is_pk())
            .map(|f| (f.field.clone(), f.searchable))
            .collect();
        assert!(
            on.contains(&("secret".into(), false))
                && on.contains(&("tags".into(), false))
                && on.contains(&("title".into(), true)),
            "{on:?}"
        );
        let value: Value = env
            .services
            .items
            .get("docs", Key::Number(1), &Query::default(), &admin)
            .await
            .unwrap();
        assert_eq!(
            value["secret"], "sesame-token",
            "switched off for the search only: the value is still there"
        );
        // A hidden field Headla makes itself (the key of a file, the stamps of the demo, the order of a junction's links) is never searched.
        let hidden_on: Vec<String> = env
            .services
            .schema
            .model_view_all(&admin)
            .await
            .unwrap()
            .iter()
            .flat_map(|c| c.fields.iter().map(move |f| (c, f)))
            .filter(|(_, f)| f.hidden && f.searchable)
            .map(|(c, f)| format!("{}.{}", c.collection, f.field))
            .collect();
        assert_eq!(hidden_on, Vec::<String>::new());
    })
    .await;
}

/// `articles.body` as a project made before issue #1008 may hold it: not searched, with its "Search by words" switch and its index on. Its stored
/// default is one today's checks refuse, which must not keep the server from starting (issue #1116).
async fn an_unsearched_body_with_its_words_switch_on(env: &Env) {
    let older =
        "UPDATE headla_fields SET searchable = false, default_value = '{\"no\": \"text\"}' \
                 WHERE collection = 'articles' AND field = 'body' AND full_text";
    let stored = sqlx::query(older).execute(&env.db.pool).await.unwrap();
    assert_eq!(stored.rows_affected(), 1);
    env.services.ctx.written().await;
}

/// Two hidden fields with their search on: the stamp Headla fills in, as a project made before the rule stored it, which a start switches off,
/// and one a person set so, which stays.
async fn hidden_fields_with_their_search_on(env: &Env, admin: &Caller) {
    let on = FieldPatch {
        hidden: Some(true),
        searchable: Some(true),
        ..FieldPatch::default()
    };
    for (collection, field) in [("articles", "date_created"), ("docs", "note")] {
        let schema = &env.services.schema;
        let saved = schema.update_field(collection, field, &on, admin).await;
        assert!(saved.is_ok(), "{collection}.{field}: {saved:?}");
    }
}

/// How many full-text indexes `articles` has.
async fn word_indexes_of_articles(env: &Env) -> i64 {
    let count = "SELECT count(*) FROM pg_indexes WHERE schemaname = current_schema() AND tablename = 'articles' AND indexname LIKE 'headla_fts_%'";
    sqlx::query_scalar(count)
        .fetch_one(&env.db.pool)
        .await
        .unwrap()
}

// Closest test: `a_field_that_is_switched_off_is_never_matched_and_json_is_off_by_default`, which reads a project made with the rule; this one
// starts from a project made before it (hidden fields Headla fills in stored with the search on), which would take that test over 50 lines.
#[tokio::test]
async fn a_start_repairs_the_search_switches_of_an_existing_project() {
    with_env(true, |env| async move {
        let admin = docs_as_admin(&env).await;
        let schema = &env.services.schema;
        an_unsearched_body_with_its_words_switch_on(&env).await;
        assert_eq!(word_indexes_of_articles(&env).await, 1);
        hidden_fields_with_their_search_on(&env, &admin).await;
        let mut repaired = schema.repair_search().await.unwrap();
        repaired.sort();
        assert_eq!(repaired, ["articles.body", "articles.date_created"]);
        let flags =
            |c: &headla_core::Collection, f: &str| c.field(f).map(|f| (f.hidden, f.searchable));
        let articles = schema.find("articles").await.unwrap();
        assert_eq!(flags(&articles, "date_created"), Some((true, false)));
        let body = articles.field("body").unwrap();
        assert!(!body.full_text && !body.searchable);
        assert_eq!(
            body.default_value,
            json!({"no": "text"}),
            "the rest of the field stays as it was stored"
        );
        assert_eq!(
            word_indexes_of_articles(&env).await,
            0,
            "the index is gone too"
        );
        let docs = schema.find("docs").await.unwrap();
        assert_eq!(flags(&docs, "note"), Some((true, true)));
        assert_eq!(found(&env, &admin, "docs", "plain").await, [3]);
        // The next start has nothing left to do.
        let again = schema.repair_search().await.unwrap();
        assert_eq!(again, Vec::<String>::new());
    })
    .await;
}

/// The ids a search finds when the list is not sorted: ranked (issue #29).
async fn ranked(env: &Env, who: &Caller, search: &str) -> Vec<i64> {
    let q = Query {
        fields: vec!["id".into()],
        search: Some(search.into()),
        limit: -1,
        ..Query::default()
    };
    let (data, _) = env.services.items.list("docs", &q, who).await.unwrap();
    data.as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["id"].as_i64())
        .collect()
}

// Closest test: `every_word_has_to_match_some_field_and_a_quoted_phrase_has_to_match_as_it_is`, which sorts by the key (`found`); the rank is
// what a list without a sort gets, so it needs a read without one.
#[tokio::test]
async fn a_list_searched_without_a_sort_puts_the_items_whose_text_holds_the_words_most_first() {
    with_env(true, |env| async move {
        let admin = docs_as_admin(&env).await;
        assert_eq!(
            ranked(&env, &admin, "42").await,
            [2, 1],
            "the text that has the word before the number that equals it"
        );
        for row in [
            json!({"title": "Plain", "note": "ranking ranking"}),
            json!({"title": "Ranking", "note": "x"}),
        ] {
            env.services
                .items
                .create("docs", &row, &admin)
                .await
                .unwrap();
        }
        assert_eq!(
            ranked(&env, &admin, "ranking").await,
            [6, 5],
            "a word of the title weighs more than one of a long text"
        );
        assert_eq!(
            found(&env, &admin, "docs", "ranking").await,
            [5, 6],
            "a sort that is asked for wins"
        );
        assert_eq!(
            ranked(&env, &admin, "").await,
            [1, 2, 3, 4, 5, 6],
            "nothing typed: the order of the keys"
        );
    })
    .await;
}
