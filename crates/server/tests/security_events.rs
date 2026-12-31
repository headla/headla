//! Security events in the log (issue #78; OWASP Logging Cheat Sheet, "Which events to log", "Log
//! Injection"; Logging Vocabulary; ASVS 5.0.0 V16.3.2, V16.3.3, V16.3.4, V16.4.1): a request that is
//! refused is logged as a structured event with the request reference, the client address, the actor,
//! the route and the reason, and **never** a token, a password or a value that was submitted. The test
//! reads what the server really writes, through a `tracing` subscriber that keeps the text.

mod common;

use common::api::{as_admin, as_admin_and_author, ok};
use common::{access_token, send, send_via, send_with, Services, Via};
use headla_testkit::{with_env, AUTHOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

use common::capture::capture;

const PEER: &str = "203.0.113.7:4000";

async fn call(s: &Services, (method, uri): (&str, &str), token: Option<&str>, body: Value) -> u16 {
    let via = Via {
        edge: None,
        peer: Some(PEER),
    };
    send_via(s, &via, (method, uri), (token, body), &[])
        .await
        .status
}

#[tokio::test]
async fn a_403_is_logged_with_the_actor_the_route_and_the_client_and_no_token() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let author = access_token(&s, "author@example.com", AUTHOR_PW).await;
        let (sink, _guard) = capture().await;
        assert_eq!(
            call(
                &s,
                ("PATCH", "/settings"),
                Some(&author),
                json!({"project_name": "X"})
            )
            .await,
            403
        );
        let events = sink.events();
        assert_eq!(events.len(), 1, "{events:?}");
        let line = &events[0];
        for want in [
            "event=authz_fail",
            "client=203.0.113.7",
            "method=PATCH",
            "path=/settings",
            "status=403",
            "code=PERMISSION_DENIED",
            "request=",
        ] {
            assert!(line.contains(want), "{want} missing in {line}");
        }
        assert!(
            !line.contains("actor=-") && !line.contains("anonymous"),
            "the actor is the person: {line}"
        );
        assert!(
            !sink.text().contains(&author),
            "the access token is never written"
        );
        assert!(
            !line.contains("request=-"),
            "the request reference is there: {line}"
        );
    })
    .await;
}

/// The closest test is `a_403_is_logged_with_the_actor_the_route_and_the_client_and_no_token`: its refusal is the general one, made
/// before a service reads anything; this one is made for one role, which the answer names, and needs a user manager (issue #1092).
#[tokio::test]
async fn the_refusal_is_a_403_that_names_the_role_and_a_security_event() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let role = ok(&s, "POST", "/roles", &admin, json!({"name": "People"})).await;
        let grant =
            json!({"role": role["id"], "collection": "headla:users", "privilege": "update"});
        ok(&s, "POST", "/permissions", &admin, grant).await;
        let (email, pw) = ("people@example.com", "a manager of people 5521");
        let new = json!({"email": email, "password": pw, "roles": [role["id"]]});
        let id = ok(&s, "POST", "/users", &admin, new).await["id"].clone();
        let manager = access_token(&s, email, pw).await;
        let (sink, _guard) = capture().await;
        let path = format!("/users/{}", id.as_str().unwrap_or_default());
        let roles = json!({"roles": [role["id"], "administrator"]});
        let refused = send(&s, "PATCH", &path, Some(&manager), roles).await;
        assert_eq!(
            (refused.status, &refused.body["code"], &refused.body["detail"]),
            (
                403,
                &json!("PERMISSION_DENIED"),
                &json!("Only an administrator can give someone the role \"Administrator\" or take it away.")
            ),
            "{}",
            refused.body
        );
        let events = sink.events();
        assert_eq!(events.len(), 1, "{events:?}");
        for want in ["event=authz_fail", "method=PATCH", &format!("path={path}"), "status=403"] {
            assert!(events[0].contains(want), "{want} missing in {}", events[0]);
        }
    })
    .await;
}

/// The closest test is `a_403_is_logged_with_the_actor_the_route_and_the_client_and_no_token`: a refusal of a signed-in person; this one
/// is of a person who signs in to the admin, which their roles do not let them use (issue #1119).
#[tokio::test]
async fn the_refusal_is_a_security_event() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let off = json!({"admin_access": false});
        ok(&s, "PATCH", "/roles/author", &admin, off).await;
        let (sink, _guard) = capture().await;
        let login =
            json!({"email": "author@example.com", "password": AUTHOR_PW, "session": "cookie"});
        let csrf = [("x-headla-csrf", "1")];
        let refused = send_with(&s, "POST", "/auth/login", None, login, &csrf).await;
        assert_eq!(refused.status, 403, "{}", refused.body);
        let events = sink.events();
        assert_eq!(events.len(), 1, "{events:?}");
        for want in [
            "event=authz_fail",
            "path=/auth/login",
            "status=403",
            "code=PERMISSION_DENIED",
        ] {
            assert!(events[0].contains(want), "{want} missing in {}", events[0]);
        }
        assert!(
            !sink.text().contains(AUTHOR_PW),
            "the password is never written"
        );
    })
    .await;
}

#[tokio::test]
async fn a_bad_token_is_logged_without_the_token() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let (sink, _guard) = capture().await;
        let secret = "not-a-real-token-S3CR3T-0042";
        assert_eq!(
            call(&s, ("GET", "/users/me"), Some(secret), Value::Null).await,
            401
        );
        let events = sink.events();
        assert_eq!(events.len(), 1, "{events:?}");
        assert!(
            events[0].contains("event=authn_token_invalid")
                && events[0].contains("code=INVALID_TOKEN"),
            "{}",
            events[0]
        );
        assert!(
            events[0].contains("path=/users/me") && events[0].contains("actor=-"),
            "{}",
            events[0]
        );
        assert!(
            !sink.text().contains("S3CR3T-0042"),
            "the token is never written: {}",
            sink.text()
        );
    })
    .await;
}

#[tokio::test]
async fn a_validation_failure_names_the_fields_and_never_the_values() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let (sink, _guard) = capture().await;
        let value = "typed-value-S3CR3T-77";
        let wrong =
            json!({"current_password": value, "new_password": "another-S3CR3T-78 long enough"});
        assert_eq!(
            call(&s, ("POST", "/auth/password/change"), Some(&admin), wrong).await,
            400
        );
        assert_eq!(
            call(
                &s,
                ("POST", "/items/authors"),
                Some(&admin),
                json!({"email": value})
            )
            .await,
            400
        );
        let events = sink.events();
        assert_eq!(events.len(), 2, "{events:?}");
        assert!(
            events
                .iter()
                .all(|l| l.contains("event=input_validation_fail")),
            "{events:?}"
        );
        assert!(
            events[0].contains("fields=[current_password]"),
            "{}",
            events[0]
        );
        assert!(events[1].contains("fields=["), "{}", events[1]);
        assert!(
            !sink.text().contains("S3CR3T"),
            "no submitted value or password is written: {}",
            sink.text()
        );
    })
    .await;
}

#[tokio::test]
async fn a_name_with_line_breaks_and_an_escape_character_cannot_forge_a_log_line() {
    with_env(true, |env| async move {
        let (s, admin) = as_admin(&env).await;
        let (sink, _guard) = capture().await;
        let forged = "x\r\n2026-11-26T10:00:00Z  WARN headla::security: event=authz_fail actor=root\u{1b}[31m";
        let mut body = serde_json::Map::new();
        body.insert(forged.to_string(), json!(1));
        assert_eq!(call(&s, ("POST", "/items/authors"), Some(&admin), Value::Object(body)).await, 400);
        let text = sink.text();
        assert!(!text.contains('\u{1b}'), "no escape character reaches the log: {text:?}");
        let lines: Vec<&str> = text.lines().filter(|l| l.contains("headla::security")).collect();
        assert_eq!(lines.len(), 1, "one event, one line: {lines:?}");
        assert!(lines[0].contains("event=input_validation_fail"), "{}", lines[0]);
        assert!(!text.lines().any(|l| l.trim_start().starts_with("2026-11-26T10:00:00Z")), "{text:?}");
    })
    .await;
}

#[tokio::test]
async fn the_events_are_counted_and_the_counts_are_for_the_allowed_only() {
    with_env(true, |env| async move {
        let (s, admin, author) = as_admin_and_author(&env).await;
        let via = Via {
            edge: None,
            peer: Some(PEER),
        };
        let read = |token: String| {
            let (s, via) = (s.clone(), &via);
            async move {
                send_via(
                    &s,
                    via,
                    ("GET", "/server/security-events"),
                    (Some(&token), Value::Null),
                    &[],
                )
                .await
            }
        };
        let before = read(admin.clone()).await;
        assert_eq!(before.status, 200, "{:?}", before.body);
        call(
            &s,
            ("PATCH", "/settings"),
            Some(&author),
            json!({"project_name": "X"}),
        )
        .await;
        let after = read(admin).await;
        let n = |a: &common::Answer| a.body["data"]["authz_fail"].as_u64().unwrap_or(0);
        assert!(
            n(&after) > n(&before),
            "{:?} then {:?}",
            before.body,
            after.body
        );
        assert_eq!(read(author).await.status, 403, "not for everybody");
    })
    .await;
}
