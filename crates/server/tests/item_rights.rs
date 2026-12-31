//! What the caller may do with one item (issue #555): `GET /items/{collection}/{id}?rights=update,delete` answers, beside the item,
//! whether the caller may change and delete it. The row policies decide as they do before a write, so the demo author may change their
//! own article and not a published article of someone else, which the author may still read; the check changes nothing.
//!
//! The closest test is `an_item_hidden_by_a_row_policy_looks_like_a_missing_one` (`api_tokens.rs`), which reads the author's articles
//! through the router; that file is at 270 lines and these checks would take it past 300, so they are a file of their own.

use headla_testkit::with_env;
use headla_testkit::{ADMIN_PW, AUTHOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

mod common;
use common::{access_token, send, Services};

/// The `rights` of the answer to a read of `path` with `rights=update,delete` (and the status).
async fn rights(s: &Services, token: &str, path: &str) -> (u16, Value) {
    let r = send(
        s,
        "GET",
        &format!("{path}?rights=update,delete"),
        Some(token),
        Value::Null,
    )
    .await;
    (r.status, r.body["rights"].clone())
}

/// The tokens of the demo author and the demo admin.
async fn people(s: &Services) -> (String, String) {
    let author = access_token(s, "author@example.com", AUTHOR_PW).await;
    (author, access_token(s, "admin@example.com", ADMIN_PW).await)
}

#[tokio::test]
async fn the_read_of_one_item_says_whether_the_row_policies_let_the_caller_change_it() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let (author, admin) = people(&s).await;
        // Article 1 is the author's own; article 2 is a published article of another author (the demo content).
        let (status, mine) = rights(&s, &author, "/items/articles/1").await;
        assert_eq!(status, 200);
        // The author role has no delete grant at all.
        assert_eq!(mine, json!({"update": true, "delete": false}));
        let theirs = send(
            &s,
            "GET",
            "/items/articles/2?rights=update,delete",
            Some(&author),
            Value::Null,
        )
        .await;
        assert_eq!(theirs.status, 200, "the author reads it");
        assert_eq!(theirs.body["data"]["id"], 2);
        assert_eq!(
            theirs.body["rights"],
            json!({"update": false, "delete": false})
        );
        let (_, all) = rights(&s, &admin, "/items/articles/2").await;
        assert_eq!(all, json!({"update": true, "delete": true}));
        // The checks wrote nothing: the item is still there, as it was.
        let after = send(&s, "GET", "/items/articles/2", Some(&admin), Value::Null).await;
        assert_eq!(after.body["data"], theirs.body["data"]);
    })
    .await;
}

// The closest test is `the_read_of_one_item_says_whether_the_row_policies_let_the_caller_change_it` above; it cannot be extended,
// because it would pass 50 lines.
#[tokio::test]
async fn only_the_asked_rights_are_answered_and_others_are_a_bad_query() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let (author, _) = people(&s).await;
        let plain = send(&s, "GET", "/items/articles/1", Some(&author), Value::Null).await;
        assert!(
            plain.body.get("rights").is_none(),
            "only asked rights are answered"
        );
        let only = send(
            &s,
            "GET",
            "/items/articles/1?rights=update",
            Some(&author),
            Value::Null,
        )
        .await;
        assert_eq!(only.body["rights"], json!({"update": true}));
        let bad = send(
            &s,
            "GET",
            "/items/articles/1?rights=publish",
            Some(&author),
            Value::Null,
        )
        .await;
        assert_eq!(bad.status, 400, "{}", bad.body);
        assert_eq!(bad.body["code"], "INVALID_QUERY_PARAMETER");
    })
    .await;
}

// The closest test is `the_read_of_one_item_says_whether_the_row_policies_let_the_caller_change_it` above; it cannot be extended,
// because it would pass 50 lines.
#[tokio::test]
async fn the_rights_tell_nothing_about_an_item_the_caller_may_not_read() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let (author, admin) = people(&s).await;
        let draft = json!({"title": "Hidden", "slug": "hidden-rights"});
        let made = send(&s, "POST", "/items/articles", Some(&admin), draft).await;
        let hidden = format!("/items/articles/{}", made.body["data"]["id"]);
        let (status, none) = rights(&s, &author, &hidden).await;
        assert_eq!((status, none), (404, Value::Null));
    })
    .await;
}

// The closest test is `the_read_of_one_item_says_whether_the_row_policies_let_the_caller_change_it` above; it cannot be extended,
// because this case needs a second connection that holds a lock while the read runs.
#[tokio::test]
async fn the_delete_right_is_read_without_waiting_for_a_writer_of_the_item() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let (_, admin) = people(&s).await;
        // A writer holds the row of article 2 in an open transaction, as a long save does.
        let mut writer = env.db.pool.begin().await.unwrap();
        sqlx::query("SELECT 1 FROM articles WHERE id = 2 FOR UPDATE")
            .execute(&mut *writer)
            .await
            .unwrap();
        // The delete right only: the update right takes the lock a save takes, by design.
        let path = "/items/articles/2?rights=delete";
        let read = send(&s, "GET", path, Some(&admin), Value::Null);
        let answer = tokio::time::timeout(std::time::Duration::from_secs(5), read).await;
        writer.rollback().await.unwrap();
        let r = answer.expect("the read of the delete right does not wait for the writer");
        assert_eq!(r.status, 200, "{}", r.body);
        assert_eq!(r.body["rights"], json!({"delete": true}));
    })
    .await;
}
