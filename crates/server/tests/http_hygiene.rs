//! HTTP hygiene of the API through the real router (RFC 9110, RFC 6750, OWASP REST Security
//! Cheat Sheet, OWASP HTTP Headers Cheat Sheet; ASVS 5.0.0 V4.1.1, V3.4.4, V14.3.2): every 401
//! has a `WWW-Authenticate` challenge, a known path with a method it lacks is 405 with `Allow`,
//! a body that is not JSON is 415, and every answer carries the security headers.

mod common;

use common::{code, send, send_with, Answer, Services};
use headla_testkit::with_env;
use headla_testkit::{ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

fn is_problem(a: &Answer) -> bool {
    a.first("content-type") == "application/problem+json"
        && a.body["type"].is_string()
        && a.body["status"] == a.status
}

#[tokio::test]
async fn every_401_carries_a_bearer_challenge() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let login = |password: &str| json!({"email": "editor@example.com", "password": password});
        let wrong = send(&s, "POST", "/auth/login", None, login("wrong password 1")).await;
        let bad = send(&s, "GET", "/users/me", Some("not-a-token"), Value::Null).await;
        let api = send(&s, "GET", "/users/me", Some("hla_unknown"), Value::Null).await;
        let refresh = json!({"refresh_token": "nothing"});
        let old = send(&s, "POST", "/auth/refresh", None, refresh).await;
        for a in [&wrong, &bad, &api, &old] {
            assert_eq!(a.status, 401, "{}", a.body);
            assert!(is_problem(a), "{}", a.body);
            assert!(
                a.first("www-authenticate")
                    .starts_with("Bearer realm=\"headla\""),
                "{:?}",
                a.headers
            );
        }
        // No credentials presented: the bare challenge. A token that failed: named.
        assert_eq!(wrong.first("www-authenticate"), "Bearer realm=\"headla\"");
        assert!(bad
            .first("www-authenticate")
            .contains("error=\"invalid_token\""));
        assert_eq!(code(&bad), json!("INVALID_TOKEN"));
        // Other statuses carry none.
        let forbidden = send(&s, "GET", "/users/me", None, Value::Null).await;
        assert_eq!(forbidden.status, 403);
        assert!(forbidden.header("www-authenticate").is_empty());
    })
    .await;
}

#[tokio::test]
async fn a_known_path_with_a_method_it_lacks_is_405_with_allow_and_an_unknown_path_is_404() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = common::access_token(&s, "admin@example.com", ADMIN_PW).await;
        for (method, path, must_allow) in [
            ("PUT", "/items/articles", "POST"),
            ("DELETE", "/auth/login", "POST"),
            ("POST", "/server/ping", "GET"),
            // ASVS 5.0.0 V13.4.4: TRACE is not supported anywhere.
            ("TRACE", "/items/articles", "GET"),
            ("TRACE", "/server/ping", "GET"),
        ] {
            let a = send(&s, method, path, Some(&admin), Value::Null).await;
            assert_eq!(
                (a.status, code(&a)),
                (405, json!("UNSUPPORTED_METHOD")),
                "{method} {path}"
            );
            assert!(is_problem(&a), "{}", a.body);
            let allow = a.first("allow");
            assert!(
                allow.contains(must_allow),
                "{method} {path}: allow {allow:?}"
            );
            assert!(!allow.contains(method), "{method} {path}: allow {allow:?}");
            assert_eq!(a.body["instance"], path);
        }
        let none = send(&s, "GET", "/no/such/route", Some(&admin), Value::Null).await;
        assert_eq!((none.status, code(&none)), (404, json!("UNKNOWN_ROUTE")));
        assert!(none.header("allow").is_empty());
        // A refusal repeats at most 64 characters of the path (issue #1705).
        let long = format!("/{}", "k".repeat(4_000));
        let none = send(&s, "GET", &long, Some(&admin), Value::Null).await;
        let told = format!("Route /{}… doesn't exist.", "k".repeat(63));
        assert_eq!(none.body["detail"], told);
    })
    .await;
}

async fn login_as(s: &Services, content_type: Option<&str>, body: &str) -> Answer {
    let mut headers = vec![];
    if let Some(t) = content_type {
        headers.push(("content-type", t));
    }
    send_text(s, &headers, body).await
}

/// POST /auth/login with exactly this text as the body; a success answer is checked against the OpenAPI document.
async fn send_text(s: &Services, headers: &[(&str, &str)], body: &str) -> Answer {
    use axum::body::Body;
    use axum::http::Request;
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let mut req = Request::builder().method("POST").uri("/auth/login");
    for (n, v) in headers {
        req = req.header(*n, *v);
    }
    let req = req.body(Body::from(body.to_string())).unwrap();
    let resp = headla::service(s.clone()).oneshot(req).await.unwrap();
    let status = resp.status().as_u16();
    let hs = headla_testkit::http::header_pairs(resp.headers());
    let bytes = resp.into_body().collect().await.unwrap().to_bytes();
    let a = Answer {
        status,
        retry_after: None,
        body: serde_json::from_slice(&bytes).unwrap_or(Value::Null),
        headers: hs,
    };
    common::documented::check(
        "POST",
        "/auth/login",
        (status, &a.first("content-type")),
        &a.body,
    );
    a
}

#[tokio::test]
async fn a_body_that_is_not_json_is_415_and_json_with_a_charset_still_works() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let json_text = format!(r#"{{"email": "editor@example.com", "password": "{EDITOR_PW}"}}"#);
        let json_text = json_text.as_str();
        let form = format!("email=editor%40example.com&password={EDITOR_PW}");
        for (what, content_type, body) in [
            ("text/plain", Some("text/plain"), json_text),
            ("a form", Some("application/x-www-form-urlencoded"), &form),
            (
                "multipart",
                Some("multipart/form-data; boundary=x"),
                json_text,
            ),
            ("no type", None, json_text),
        ] {
            let a = login_as(&s, content_type, body).await;
            assert_eq!(
                (a.status, code(&a)),
                (415, json!("UNSUPPORTED_CONTENT_TYPE")),
                "{what}"
            );
            assert!(is_problem(&a), "{}", a.body);
            assert_eq!(a.first("accept"), "application/json", "{what}");
        }
        for ok in [
            "application/json",
            "application/json; charset=utf-8",
            "APPLICATION/JSON;charset=UTF-8",
            "application/vnd.api+json",
        ] {
            let a = login_as(&s, Some(ok), json_text).await;
            assert_eq!(a.status, 200, "{ok}: {}", a.body);
        }
        // Without content there is nothing to type: a request without a body needs no type, and
        // an empty body is the usual 400, not a 415.
        let empty = login_as(&s, Some("text/plain"), "").await;
        assert_eq!((empty.status, code(&empty)), (400, json!("INVALID_BODY")));
        let gone = send_with(&s, "GET", "/server/ping", None, Value::Null, &[]).await;
        assert_eq!(gone.status, 200);
    })
    .await;
}

#[tokio::test]
async fn every_answer_carries_the_security_headers() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let signed = common::sign_in(&s, "editor@example.com", EDITOR_PW, "curl/8").await;
        let out = json!({"refresh_token": signed.refresh});
        let answers = [
            (
                "a success",
                send(&s, "GET", "/server/ping", None, Value::Null).await,
            ),
            ("a success with data", common::me(&s, &signed.access).await),
            (
                "a problem",
                send(&s, "GET", "/users/me", Some("bad"), Value::Null).await,
            ),
            (
                "a 404",
                send(&s, "GET", "/no/such", None, Value::Null).await,
            ),
            (
                "a 405",
                send(&s, "PUT", "/items/articles", None, Value::Null).await,
            ),
            ("a 204", send(&s, "POST", "/auth/logout", None, out).await),
        ];
        assert_eq!(answers[5].1.status, 204);
        for (what, a) in &answers {
            assert_eq!(a.first("cache-control"), "no-store", "{what}");
            assert_eq!(a.first("x-content-type-options"), "nosniff", "{what}");
            let csp = a.first("content-security-policy");
            assert!(
                csp.contains("frame-ancestors 'none'") && csp.contains("default-src 'none'"),
                "{what}: {csp}"
            );
            assert_eq!(a.first("referrer-policy"), "no-referrer", "{what}");
            assert_eq!(a.first("x-frame-options"), "DENY", "{what}");
            // Issue #1500: without a list every website may read an answer, never with the cookie.
            assert_eq!(a.first("access-control-allow-origin"), "*", "{what}");
            let credentials = a.header("access-control-allow-credentials");
            assert!(credentials.is_empty(), "{what}");
        }
    })
    .await;
}
