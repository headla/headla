//! The search of a list through the API (issue #105): the `searchable` switch of a field (off by default for a hidden field and for JSON, changed with
//! `PATCH /fields/{collection}/{field}`), the terms of `?search=`, and the count of what matches.

mod common;

use common::api::ok;
use common::{access_token, send, Services};
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};
use std::sync::Arc;

async fn ids(s: &Services, token: &str, search: &str) -> Vec<i64> {
    let q = headla_testkit::http::query_value(search);
    let rows = ok(
        s,
        "GET",
        &format!("/items/notes?fields=id&sort=id&search={q}"),
        token,
        Value::Null,
    )
    .await;
    rows.as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["id"].as_i64())
        .collect()
}

async fn notes(s: &Services, admin: &str) {
    let fields = json!([
        {"field": "title", "type": "string"},
        {"field": "token", "type": "string", "meta": {"hidden": true}},
        {"field": "payload", "type": "json"},
        {"field": "due", "type": "dateTime"},
        {"field": "done", "type": "boolean"}
    ]);
    ok(
        s,
        "POST",
        "/collections",
        admin,
        // Number keys: this test reads items by their counter (1, 2, …) and in key order; a collection without an ID type gets random UUIDs (issue #286).
        json!({"collection": "notes", "meta": {"id_type": "number"}, "fields": fields}),
    )
    .await;
    let rows = [
        json!({"title": "Plan the launch", "token": "reset-abc123", "payload": {"k": "marker"}, "due": "2026-12-01T09:00:00Z", "done": false}),
        json!({"title": "Write the docs", "token": "reset-xyz789", "payload": {}, "due": "2026-12-02T09:00:00Z", "done": true}),
    ];
    for row in rows {
        ok(s, "POST", "/items/notes", admin, row).await;
    }
}

/// The services of `env`, the administrator's token and the collection `notes`.
async fn with_notes(env: &headla_testkit::Env) -> (Services, String) {
    let s: Services = Arc::new(env.offline_services());
    let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
    notes(&s, &admin).await;
    (s, admin)
}

/// The `searchable` switch of a field of `notes`, as the API shows it.
async fn is_on(s: &Services, admin: &str, field: &str) -> Value {
    ok(
        s,
        "GET",
        &format!("/fields/notes/{field}"),
        admin,
        Value::Null,
    )
    .await["meta"]["searchable"]
        .clone()
}

/// Switch the field on or off.
async fn switch(s: &Services, admin: &str, field: &str, on: bool) {
    let body = json!({"meta": {"searchable": on}});
    ok(s, "PATCH", &format!("/fields/notes/{field}"), admin, body).await;
}

#[tokio::test]
async fn a_hidden_field_and_json_are_not_searched_until_they_are_switched_on_and_off_again() {
    with_env(true, |env| async move {
        let (s, admin) = with_notes(&env).await;
        let defaults = (
            is_on(&s, &admin, "title").await,
            is_on(&s, &admin, "token").await,
            is_on(&s, &admin, "payload").await,
        );
        assert_eq!(defaults, (json!(true), json!(false), json!(false)));
        let none = Vec::<i64>::new();
        assert_eq!(
            ids(&s, &admin, "abc123").await,
            none,
            "a hidden field, such as a token, is not searched"
        );
        assert_eq!(ids(&s, &admin, "marker").await, none, "nor JSON");
        switch(&s, &admin, "token", true).await;
        assert_eq!(is_on(&s, &admin, "token").await, json!(true));
        assert_eq!(ids(&s, &admin, "abc123").await, [1], "switched on");
        switch(&s, &admin, "token", false).await;
        assert_eq!(ids(&s, &admin, "abc123").await, none, "switched off again");
        switch(&s, &admin, "title", false).await;
        assert_eq!(
            ids(&s, &admin, "launch").await,
            none,
            "a title can be left out too"
        );
    })
    .await;
}

#[tokio::test]
async fn several_words_a_phrase_a_day_and_yes_are_understood_and_counted() {
    with_env(true, |env| async move {
        let (s, admin) = with_notes(&env).await;
        assert_eq!(
            ids(&s, &admin, "launch plan").await,
            [1],
            "two words, in any order"
        );
        assert_eq!(ids(&s, &admin, "\"plan the\"").await, [1]);
        assert_eq!(ids(&s, &admin, "\"the plan\"").await, Vec::<i64>::new());
        assert_eq!(ids(&s, &admin, "2026-12-02").await, [2], "a day");
        assert_eq!(ids(&s, &admin, "yes").await, [2], "a boolean");
        assert_eq!(
            ids(&s, &admin, "the 2026-12-01 no").await,
            [1],
            "a word, a day and a no, each in a different field"
        );
        let count = send(
            &s,
            "GET",
            "/items/notes?search=the&count=matching&limit=1",
            Some(&admin),
            Value::Null,
        )
        .await;
        assert_eq!(count.body["count"]["matching"], 2, "{:?}", count.body);
    })
    .await;
}

// Closest test: `several_words_a_phrase_a_day_and_yes_are_understood_and_counted`, which reads one list; the project-wide search is another route
// (`GET /search`, issue #29), with its own limit.
#[tokio::test]
async fn the_project_wide_search_answers_the_hits_of_each_collection_and_refuses_a_wrong_limit() {
    with_env(true, |env| async move {
        let (s, admin) = with_notes(&env).await;
        let found = ok(&s, "GET", "/search?search=launch", &admin, Value::Null).await;
        let notes = found.as_array().into_iter().flatten().find(|g| g["collection"] == "notes");
        assert_eq!(
            notes,
            Some(&json!({"collection": "notes", "matching": 1, "hits": [{"key": 1, "title": "Plan the launch", "snippet": null}]})),
            "{found}"
        );
        assert_eq!(ok(&s, "GET", "/search", &admin, Value::Null).await, json!([]), "nothing to search for");
        for bad in ["0", "21", "x"] {
            let r = send(&s, "GET", &format!("/search?search=launch&limit={bad}"), Some(&admin), Value::Null).await;
            assert_eq!(r.status, 400, "{bad}: {:?}", r.body);
        }
        let one = ok(&s, "GET", "/search?search=the&limit=1", &admin, Value::Null).await;
        let notes = one.as_array().into_iter().flatten().find(|g| g["collection"] == "notes").cloned().unwrap_or_default();
        assert_eq!((notes["matching"].clone(), notes["hits"].as_array().map(Vec::len)), (json!(2), Some(1)));
        // Texts without a space (issue #1231), one of them the title (issue #1264): a hit shows a short line with the match, never the text.
        let run = "x".repeat(200_000);
        for (field, kind) in [("body", "text"), ("title", "string")] {
            let (scans, word) = (format!("{field}_scans"), format!("{field}needle"));
            let made = json!({"collection": scans, "meta": {"id_type": "number"}, "fields": [{"field": field, "type": kind}]});
            ok(&s, "POST", "/collections", &admin, made).await;
            for _ in 0..5 {
                ok(&s, "POST", &format!("/items/{scans}"), &admin, json!({field: format!("{run}{word}{run}")})).await;
            }
            let long = ok(&s, "GET", &format!("/search?search={word}"), &admin, Value::Null).await;
            let size = long.to_string().len();
            assert!(size < 5_000, "{field}: {size} bytes for five hits");
            let lines = long[0]["hits"].as_array().into_iter().flatten().filter_map(|h| h["snippet"].as_str());
            assert_eq!(lines.filter(|l| l.contains(&word)).count(), 5, "{field}: each line holds the word: {long}");
        }
    })
    .await;
}

/// The ids `search` finds in `posts`.
async fn posts_found(s: &Services, token: &str, search: &str) -> Vec<i64> {
    let q = headla_testkit::http::query_value(search);
    let rows = ok(
        s,
        "GET",
        &format!("/items/posts?fields=id&sort=id&search={q}"),
        token,
        Value::Null,
    )
    .await;
    rows.as_array()
        .into_iter()
        .flatten()
        .filter_map(|r| r["id"].as_i64())
        .collect()
}

// Closest test: `several_words_a_phrase_a_day_and_yes_are_understood_and_counted`, whose `notes` have no long text; a long text there would change
// the hits and lines of the project-wide search test above, so the search language (issue #293) has a collection of its own.
#[tokio::test]
async fn a_collection_is_searched_in_the_language_its_settings_choose_and_an_unknown_one_is_refused(
) {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let made = json!({"collection": "posts", "meta": {"id_type": "number"}, "fields": [{"field": "body", "type": "text", "meta": {"full_text": true}}]});
        ok(&s, "POST", "/collections", &admin, made).await;
        ok(&s, "POST", "/items/posts", &admin, json!({"body": "We run every morning"})).await;
        let shown = ok(&s, "GET", "/collections/posts", &admin, Value::Null).await;
        assert_eq!(shown["meta"]["search_language"], "simple", "{shown}");
        assert_eq!(posts_found(&s, &admin, "running").await, Vec::<i64>::new(), "whole words only");
        ok(&s, "PATCH", "/collections/posts", &admin, json!({"meta": {"search_language": "english"}})).await;
        let shown = ok(&s, "GET", "/collections/posts", &admin, Value::Null).await;
        assert_eq!(shown["meta"]["search_language"], "english");
        assert_eq!(posts_found(&s, &admin, "running").await, [1], "the stem of an English word");
        // The `full_text` switch of the field: shown, and with it off the text is found by its letters only.
        let switch = |on: bool| json!({"meta": {"full_text": on}});
        let field = ok(&s, "PATCH", "/fields/posts/body", &admin, switch(false)).await;
        assert_eq!(field["meta"]["full_text"], false, "{field}");
        assert_eq!(posts_found(&s, &admin, "running").await, Vec::<i64>::new());
        ok(&s, "PATCH", "/fields/posts/body", &admin, switch(true)).await;
        assert_eq!(posts_found(&s, &admin, "running").await, [1]);
        let export = ok(&s, "GET", "/model/export", &admin, Value::Null).await;
        let posts = export["collections"].as_array().and_then(|a| a.iter().find(|c| c["collection"] == "posts")).cloned();
        assert_eq!(posts.map(|c| c["meta"]["search_language"].clone()), Some(json!("english")));
        for refused in ["klingon", "English'; --"] {
            let r = send(&s, "PATCH", "/collections/posts", Some(&admin), json!({"meta": {"search_language": refused}})).await;
            assert_eq!(r.status, 400, "{refused}: {:?}", r.body);
            assert!(r.body.to_string().contains("search_language"), "the problem names the setting: {:?}", r.body);
        }
        let kept = ok(&s, "GET", "/collections/posts", &admin, Value::Null).await;
        assert_eq!(kept["meta"]["search_language"], "english", "a refused language changes nothing");
        // A collection made with a language keeps it; one made with an unsafe name is refused and not made.
        let made_in = |name: &str, language: &str| json!({"collection": name, "meta": {"search_language": language}});
        ok(&s, "POST", "/collections", &admin, made_in("pages", "english")).await;
        let pages = ok(&s, "GET", "/collections/pages", &admin, Value::Null).await;
        assert_eq!(pages["meta"]["search_language"], "english", "{pages}");
        let r = send(&s, "POST", "/collections", Some(&admin), made_in("drafts", "English'; --")).await;
        assert_eq!(r.status, 400, "{:?}", r.body);
        assert!(r.body.to_string().contains("search_language"), "{:?}", r.body);
    })
    .await;
}

/// How many full-text indexes the table `posts` has.
async fn word_indexes(env: &headla_testkit::Env) -> i64 {
    sqlx::query_scalar(
        "SELECT count(*) FROM pg_indexes WHERE schemaname = current_schema() AND tablename = 'posts' AND indexname LIKE 'headla_fts_%'",
    )
    .fetch_one(&env.db.pool)
    .await
    .unwrap_or(-1)
}

// Closest test: `a_collection_is_searched_in_the_language_its_settings_choose_and_an_unknown_one_is_refused`, which switches `full_text` on a
// searched field; it is at the 50-line limit, so the fields that are not searched (issue #1008) have a test of their own.
#[tokio::test]
async fn only_a_searched_field_is_found_by_its_words_and_one_no_longer_searched_loses_its_index() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let body = |meta: Value| json!({"field": "body", "type": "text", "meta": meta});
        let made = json!({"collection": "posts", "meta": {"id_type": "number", "search_language": "english"}, "fields": [body(json!({"full_text": true}))]});
        ok(&s, "POST", "/collections", &admin, made).await;
        ok(&s, "POST", "/items/posts", &admin, json!({"body": "We run every morning"})).await;
        let switches = |f: &Value| (f["meta"]["searchable"] == true, f["meta"]["full_text"] == true);
        assert_eq!((posts_found(&s, &admin, "running").await, word_indexes(&env).await), (vec![1], 1));
        // Asked for on a field that is not searched, or is hidden: refused by name, and nothing of the change is saved.
        for meta in [json!({"full_text": true, "searchable": false}), json!({"full_text": true, "hidden": true})] {
            let r = send(&s, "PATCH", "/fields/posts/body", Some(&admin), json!({"meta": meta})).await;
            assert_eq!(r.status, 400, "{meta}: {:?}", r.body);
            assert!(r.body.to_string().contains("full_text"), "the problem names the switch: {:?}", r.body);
            let kept = ok(&s, "GET", "/fields/posts/body", &admin, Value::Null).await;
            assert_eq!((switches(&kept), &kept["meta"]["hidden"]), ((true, true), &json!(false)), "{kept}");
            let mut new = body(meta);
            new["field"] = json!("notes");
            let r = send(&s, "POST", "/fields/posts", Some(&admin), new).await;
            assert_eq!(r.status, 400, "a new field: {:?}", r.body);
        }
        assert_eq!(word_indexes(&env).await, 1);
        // Its search switched off, the field loses the other switch and the index in the same change.
        let off = ok(&s, "PATCH", "/fields/posts/body", &admin, json!({"meta": {"searchable": false}})).await;
        assert_eq!((switches(&off), word_indexes(&env).await), ((false, false), 0), "{off}");
        let r = send(&s, "PATCH", "/fields/posts/body", Some(&admin), json!({"meta": {"full_text": true}})).await;
        assert_eq!(r.status, 400, "still not searched: {:?}", r.body);
        // Searched again and asked for, it has its index back and the search uses it.
        let on = ok(&s, "PATCH", "/fields/posts/body", &admin, json!({"meta": {"searchable": true, "full_text": true}})).await;
        assert_eq!((switches(&on), word_indexes(&env).await), ((true, true), 1), "{on}");
        assert_eq!(posts_found(&s, &admin, "running").await, [1]);
        let hidden = ok(&s, "PATCH", "/fields/posts/body", &admin, json!({"meta": {"hidden": true}})).await;
        assert_eq!((switches(&hidden), word_indexes(&env).await), ((false, false), 0), "{hidden}");
    })
    .await;
}
