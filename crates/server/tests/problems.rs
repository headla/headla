//! Every API error through the real router is an RFC 9457 problem
//! (`application/problem+json`): status, type, instance, code and field errors.

mod common;

use headla_testkit::with_env;
use headla_testkit::{ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// (status, content type, body) of one request; a success answer is checked against the OpenAPI document (#829).
async fn call_typed(
    services: Arc<headla_services::Services>,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: &str,
) -> (u16, String, Value) {
    common::documented::call(services, (method, uri), token, body).await
}

type Services = Arc<headla_services::Services>;

/// The access token of a demo login.
async fn token(s: &Services, email: &str, password: &str) -> String {
    let body = json!({"email": email, "password": password}).to_string();
    let (_, _, v) = call_typed(s.clone(), "POST", "/auth/login", None, &body).await;
    v["data"]["access_token"].as_str().unwrap().to_string()
}

/// Check one answer: status, media type, and every member of the problem.
fn assert_problem(uri: &str, answer: &(u16, String, Value), status: u16, code: &str) {
    let (st, kind, v) = answer;
    assert_eq!(
        (*st, kind.as_str()),
        (status, "application/problem+json"),
        "{uri}"
    );
    assert_eq!(v["instance"], uri.split('?').next().unwrap_or(uri), "{uri}");
    assert_eq!(
        (v["code"].clone(), v["status"].clone()),
        (json!(code), json!(status)),
        "{uri}"
    );
    let slug = code.to_lowercase().replace('_', "-");
    assert_eq!(
        v["type"],
        format!("https://headla.com/problems/{slug}"),
        "{uri}"
    );
    assert!(v["title"].as_str().is_some_and(|t| !t.is_empty()), "{uri}");
    assert!(v["detail"].as_str().is_some_and(|t| !t.is_empty()), "{uri}");
    assert!(v["errors"].is_array(), "{uri}");
}

#[tokio::test]
async fn every_error_is_problem_json() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = token(&s, "admin@example.com", ADMIN_PW).await;
        let editor = token(&s, "editor@example.com", EDITOR_PW).await;
        let wrong = r#"{"email": "editor@example.com", "password": "nope"}"#;
        let dup = r#"{"title": "x", "slug": "getting-started"}"#;
        let empty = r#"{"title": ""}"#;
        let (a, ed) = (Some(admin.as_str()), Some(editor.as_str()));
        let cases = [
            (
                "GET",
                "/items/articles?limit=abc",
                a,
                "",
                400,
                "INVALID_QUERY_PARAMETER",
            ),
            (
                "POST",
                "/auth/login",
                None,
                wrong,
                401,
                "INVALID_CREDENTIALS",
            ),
            ("GET", "/users", ed, "", 403, "PERMISSION_DENIED"),
            ("GET", "/no/such/route", a, "", 404, "UNKNOWN_ROUTE"),
            ("POST", "/items/articles", a, dup, 409, "DUPLICATE_VALUE"),
            (
                "POST",
                "/items/articles",
                a,
                empty,
                400,
                "VALIDATION_FAILED",
            ),
        ];
        for (method, uri, tok, body, status, code) in cases {
            let answer = call_typed(s.clone(), method, uri, tok, body).await;
            assert_problem(uri, &answer, status, code);
        }
    })
    .await;
}

#[tokio::test]
async fn an_invalid_field_is_named_and_the_inside_stays_hidden() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = token(&s, "admin@example.com", ADMIN_PW).await;
        let t = Some(admin.as_str());
        let (_, _, v) =
            call_typed(s.clone(), "POST", "/items/articles", t, r#"{"title": ""}"#).await;
        assert_eq!(v["errors"][0]["field"], "title", "{v}");
        let bad = r#"{"title": "t", "views": "many"}"#;
        let (st, _, v) = call_typed(s.clone(), "POST", "/items/articles", t, bad).await;
        let text = v.to_string();
        assert_eq!(st, 400, "{text}");
        for word in ["SELECT", "INSERT", "sqlx", "postgres", "pg_catalog"] {
            assert!(!text.contains(word), "{word} leaked: {text}");
        }
    })
    .await;
}
