//! The old key of a field of a single-item collection (issue #1460): the first `PATCH` makes its one item and the ones after it change it,
//! so the old key works for the right that the write really needs.
//!
//! The closest test is `an_old_key_works_for_who_may_only_make_the_item_of_a_single_item_collection` in
//! `crates/server/tests/hidden_old_keys.rs`. It cannot be extended: the merge gate runs only the tests of this crate for
//! `middleware::alias`, and `old_keys.rs` has no room for these callers under 300 lines.

mod common;

use axum::Router;
use headla_core::ApiError;
use headla_testkit::http::request;
use headla_testkit::{with_env, ADMIN_PW, AUTHOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::Duration;

/// The data of the answer to a `POST` of the administrator, which has to work.
async fn made(app: &Router, admin: &str, uri: &str, body: Value) -> Value {
    let (status, said) = common::send(app, "POST", uri, Some(admin), &body.to_string()).await;
    assert_eq!(status, 200, "{uri}: {said}");
    said["data"].clone()
}

/// The token of a new person who may write `slogan` of the imprint with `privilege`, its `note` with `other`, and read only the ID.
async fn writer(app: &Router, admin: &str, privilege: &str, other: &str) -> String {
    let role = made(app, admin, "/roles", json!({"name": privilege})).await["id"].clone();
    for (privilege, column) in [(privilege, "slogan"), (other, "note"), ("select", "id")] {
        let grant = json!({"role": role, "collection": "imprint", "privilege": privilege, "columns": [column]});
        made(app, admin, "/permissions", grant).await;
    }
    let email = format!("{privilege}-1460@example.com");
    let password = "writes the imprint 1460";
    let person = json!({"email": email, "password": password, "roles": [role]});
    made(app, admin, "/users", person).await;
    common::sign_in(app, &email, password).await
}

/// The answer to a `PATCH` of the imprint that writes `key`, which is `{}` in what it says, and whether it carries the notice of an old key.
async fn patched(app: &Router, token: &str, key: &str) -> (u16, String, bool) {
    let body = json!({ key: "x" }).to_string();
    let sent = request("PATCH", "/items/imprint", Some(token), &body);
    let a = common::exchange(app, sent).await;
    let said = a.body.to_string().replace(key, "{}");
    (a.status, said, !a.all("deprecation").is_empty())
}

#[tokio::test]
async fn the_old_key_in_a_single_item_collection_follows_the_write_that_is_made() {
    with_env(true, |env| async move {
        let (app, admin) = common::as_admin(&env).await;
        let fields =
            json!([{"field": "motto", "type": "string"}, {"field": "note", "type": "string"}]);
        let imprint =
            json!({"collection": "imprint", "meta": {"is_single": true}, "fields": fields});
        made(&app, &admin, "/collections", imprint).await;
        let rename = json!({"to": "slogan", "alias_days": 3});
        made(&app, &admin, "/fields/imprint/motto/rename", rename).await;
        let adder = writer(&app, &admin, "insert", "update").await;
        let changer = writer(&app, &admin, "update", "insert").await;
        // While there is no item the write makes it; the adder's then does, and from there on a write changes it.
        for (allowed, refused) in [(&adder, &changer), (&changer, &adder)] {
            let hidden = patched(&app, refused, "motto").await;
            assert_eq!((hidden.0, hidden.2), (400, false), "{}", hidden.1);
            assert!(!hidden.1.contains("slogan"), "{}", hidden.1);
            assert_eq!(hidden, patched(&app, refused, "nope").await);
            let (status, said, notice) = patched(&app, allowed, "motto").await;
            assert_eq!((status, notice), (200, true), "{said}");
        }
    })
    .await;
}

/// Make the single-item collection `imprint`, which is called `colophon` now; the token of the author, who may do nothing with it.
async fn renamed_imprint(app: &Router, admin: &str) -> String {
    let fields = json!([{"field": "motto", "type": "string"}]);
    let imprint = json!({"collection": "imprint", "meta": {"is_single": true}, "fields": fields});
    made(app, admin, "/collections", imprint).await;
    let rename = json!({"to": "colophon", "alias_days": 3});
    made(app, admin, "/collections/imprint/rename", rename).await;
    common::sign_in(app, "author@example.com", AUTHOR_PW).await
}

/// The status and the code of the answer to a `PATCH` of the one item of `key`.
async fn wrote(app: &Router, token: &str, key: &str) -> (u16, Value) {
    wrote_as(app, Some(token), key).await
}

/// [`wrote`], of a person who is not signed in when there is no `token`.
async fn wrote_as(app: &Router, token: Option<&str>, key: &str) -> (u16, Value) {
    let uri = format!("/items/{key}");
    let sent = request("PATCH", &uri, token, r#"{"motto": "x"}"#);
    let a = common::exchange(app, sent).await;
    (a.status, a.body["code"].clone())
}

/// Closest test: the one above. It cannot be extended: this one needs services with a short time limit and a table that is locked.
#[tokio::test]
async fn an_old_key_that_could_not_be_read_answers_why_and_only_to_who_may_use_it() {
    with_env(true, |env| async move {
        let (app, admin) = common::as_admin(&env).await;
        let author = renamed_imprint(&app, &admin).await;
        let hurried = common::app_over(env.services_with_limit(Duration::from_secs(2)).0);
        let locked = env
            .open_beside("LOCK TABLE colophon IN ACCESS EXCLUSIVE MODE")
            .await;
        let (status, code) = wrote(&hurried, &admin, "imprint").await;
        assert_eq!((status, code), (503, json!("REQUEST_TOOK_TOO_LONG")));
        let unknown = wrote(&hurried, &author, "nope").await;
        assert_eq!(wrote(&hurried, &author, "imprint").await, unknown);
        locked.rollback().await.unwrap();
        assert_eq!(wrote(&hurried, &admin, "imprint").await.0, 200);
    })
    .await;
}

/// Issue #1631. Closest test: the one above. It cannot be extended: its requests end at a short limit, before the connection can be dropped.
#[tokio::test]
async fn a_dropped_connection_answers_503_for_the_old_key_and_for_the_new_one() {
    with_env(true, |env| async move {
        let (app, admin) = common::as_admin(&env).await;
        let author = renamed_imprint(&app, &admin).await;
        let mut locked = env
            .open_beside("LOCK TABLE colophon IN ACCESS EXCLUSIVE MODE")
            .await;
        for key in ["imprint", "colophon"] {
            let answer = env.dropped(&mut locked, wrote(&app, &admin, key)).await;
            assert_eq!(answer, (503, json!("TEMPORARILY_UNAVAILABLE")), "{key}");
        }
        // Who may not use the collection is refused before the look-up, by either key as by one that never existed.
        let unknown = wrote(&app, &author, "nope").await;
        assert_eq!(unknown, (403, json!("PERMISSION_DENIED")));
        for key in ["imprint", "colophon"] {
            assert_eq!(wrote(&app, &author, key).await, unknown, "{key}");
        }
        locked.rollback().await.unwrap();
        assert_eq!(wrote(&app, &admin, "imprint").await.0, 200);
    })
    .await;
}

/// Issue #1631: the rights of the caller come from the same read as the old keys, so when it fails twice every key gets the same error for
/// everyone, a person who is not signed in too, and nobody learns which one means something. A read that fails once is made again and no
/// request ends for it, unless it took too long or failed after a wait
/// (issue #1678). Closest test: the one above. It cannot be extended: here the
/// read of the model fails, not that of the item.
#[tokio::test]
async fn a_failed_read_of_the_old_keys_is_an_error_and_not_an_unknown_key() {
    with_env(true, |env| async move {
        let (services, reads) = env.services_with_failing_reads();
        let app = common::app_over(Arc::new(services));
        let admin = common::sign_in(&app, "admin@example.com", ADMIN_PW).await;
        let author = renamed_imprint(&app, &admin).await;
        for token in [Some(admin.as_str()), Some(author.as_str()), None] {
            for key in ["imprint", "colophon", "nope"] {
                let usual = wrote_as(&app, token, key).await;
                assert_ne!(usual.0, 500, "{key}");
                reads.fail(0, 1);
                assert_eq!(wrote_as(&app, token, key).await, usual, "{key}");
                assert_eq!(reads.left(), 0, "{key}");
                reads.fail(0, 2);
                let answer = wrote_as(&app, token, key).await;
                assert_eq!(answer, (500, json!("INTERNAL_ERROR")), "{key}");
                assert_eq!(reads.left(), 0, "{key}");
            }
        }
        // A read that took too long has used up the time of the request: it is not made again, so the second failure is still to come.
        reads.fail_with(ApiError::TookTooLong, 0, 2);
        let answer = wrote_as(&app, None, "imprint").await;
        assert_eq!(answer, (503, json!("REQUEST_TOOK_TOO_LONG")));
        assert_eq!(reads.left(), 1, "a read that took too long is made once");
        // Nor is one that failed after a wait, as for a free connection: the request would wait for the same time again.
        let away = ApiError::Unavailable("The database can't be reached right now.".into());
        reads.fail_late(away, Duration::from_millis(1100), (0, 2));
        let answer = wrote_as(&app, None, "imprint").await;
        assert_eq!(answer, (503, json!("TEMPORARILY_UNAVAILABLE")));
        assert_eq!(
            reads.left(),
            1,
            "a read that failed after a wait is made once"
        );
        // A token that is refused is told so, whatever could not be read.
        reads.fail(0, 2);
        assert_eq!(wrote(&app, "not-a-token", "imprint").await.0, 401);
        assert_eq!(wrote(&app, &admin, "imprint").await.0, 200);
    })
    .await;
}
