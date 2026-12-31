//! `GET /users/me/abilities` through the API router of this crate (issue #544): what the demo administrator, editor and
//! author may do, and no answer without a sign-in.
//!
//! The closest test is `signed_in_abilities_through_http` in `crates/server/tests/http.rs`, which asks the same route as the
//! editor through the whole app. It cannot be extended for this: the merge gate's mutation run (#521) runs only the tests of
//! the crate it changes, so a route of `headla-api` needs a test in `headla-api` that reaches it.

mod common;

use common::call;
use headla_testkit::http::request;
use headla_testkit::{with_env, ADMIN_PW, AUTHOR_PW, EDITOR_PW};
use serde_json::{json, Value};

/// The abilities answer of the person signed in with `email` and `password`.
async fn abilities_of(app: &axum::Router, email: &str, password: &str) -> Value {
    let login = json!({"email": email, "password": password}).to_string();
    let (st, v) = call(app, request("POST", "/auth/login", None, &login)).await;
    assert_eq!(st, 200, "{email} signs in: {v}");
    let token = v["data"]["access_token"].as_str().unwrap().to_string();
    let (st, v) = call(app, request("GET", "/users/me/abilities", Some(&token), "")).await;
    assert_eq!(st, 200, "{email} reads their abilities: {v}");
    v["data"].clone()
}

/// The privileges `answer` lists on `on` (None: the target is left out).
fn held(answer: &Value, on: &str) -> Option<Value> {
    let list = answer["granted"].as_array().cloned().unwrap_or_default();
    list.into_iter()
        .find(|g| g["on"] == on)
        .map(|g| g["privileges"].clone())
}

/// The demo database's full answer for a role that may do everything on a collection.
fn all() -> Value {
    json!(["select", "insert", "update", "delete"])
}

#[tokio::test]
async fn the_demo_administrator_reads_what_they_may_do() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let admin = abilities_of(&app, "admin@example.com", ADMIN_PW).await;
        assert_eq!(admin["superuser"], json!(true));
        assert_eq!(held(&admin, "articles"), Some(all()));
        let schema = held(&admin, "headla:schema").unwrap_or_default();
        assert!(
            schema
                .as_array()
                .is_some_and(|p| p.contains(&json!("select"))),
            "admin manages the model: {schema}"
        );
    })
    .await;
}

#[tokio::test]
async fn the_demo_editor_reads_what_they_may_do() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let editor = abilities_of(&app, "editor@example.com", EDITOR_PW).await;
        assert_eq!(editor["superuser"], json!(false));
        assert_eq!(held(&editor, "articles"), Some(all()));
        assert_eq!(
            held(&editor, "site_settings"),
            Some(json!(["select", "update"]))
        );
        assert_eq!(
            (
                held(&editor, "headla:schema"),
                held(&editor, "headla:settings")
            ),
            (None, None)
        );
    })
    .await;
}

#[tokio::test]
async fn the_demo_author_reads_what_they_may_do() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let author = abilities_of(&app, "author@example.com", AUTHOR_PW).await;
        assert_eq!(author["superuser"], json!(false));
        assert_eq!(
            held(&author, "articles"),
            Some(json!(["select", "insert", "update"]))
        );
        assert_eq!(held(&author, "authors"), Some(json!(["select"])));
        assert_eq!(
            (
                held(&author, "headla:schema"),
                held(&author, "headla:users")
            ),
            (None, None)
        );
    })
    .await;
}

#[tokio::test]
async fn nobody_signed_out_reads_abilities() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        // Without a sign-in the route refuses, as `/users/me` does.
        let (st, v) = call(&app, request("GET", "/users/me/abilities", None, "")).await;
        assert_eq!((st, v["code"].as_str()), (403, Some("PERMISSION_DENIED")));
    })
    .await;
}
