//! The generic sign-in routes: `GET /auth/methods`, `POST /auth/{method}/start`, `/auth/{method}/callback` and
//! `/auth/{method}/enrol`. The password method starts like `/auth/login` (which stays as its alias), with the
//! same answers; a method that does not exist, or a step it does not have, is a 404 problem.

mod common;

use common::{code, login, send, token};
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};
use std::sync::Arc;

#[tokio::test]
async fn the_methods_are_listed_without_signing_in() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let answer = send(&s, "GET", "/auth/methods", None, Value::Null).await;
        assert_eq!(answer.status, 200, "{}", answer.body);
        let list = answer.body["data"].as_array().cloned().unwrap_or_default();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0]["id"], "password");
        assert_eq!(list[0]["flow"], "credentials");
        assert!(list[0]["label"].as_str().is_some_and(|l| !l.is_empty()));
    })
    .await;
}

#[tokio::test]
async fn starting_the_password_method_is_the_same_as_logging_in() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let body = json!({"email": "admin@example.com", "password": ADMIN_PW});
        let started = send(&s, "POST", "/auth/password/start", None, body).await;
        assert_eq!(started.status, 200, "{}", started.body);
        assert!(started.body["data"]["access_token"].as_str().is_some());
        // A wrong password and an unknown address: the answer of `/auth/login`, to the word.
        for (email, secret) in [
            ("admin@example.com", "not the password"),
            ("nobody@example.com", ADMIN_PW),
        ] {
            let body = json!({"email": email, "password": secret});
            let by_start = send(&s, "POST", "/auth/password/start", None, body).await;
            let by_login = login(&s, email, secret).await;
            assert_eq!(by_start.status, 401);
            assert_eq!(code(&by_start), code(&by_login));
            assert_eq!(by_start.body["detail"], by_login.body["detail"]);
        }
    })
    .await;
}

#[tokio::test]
async fn an_unknown_method_and_a_step_a_method_does_not_have_are_404() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let access = token(&s, "admin@example.com", ADMIN_PW).await;
        let unknown = send(&s, "POST", "/auth/nothing/start", None, json!({})).await;
        assert_eq!(unknown.status, 404, "{}", unknown.body);
        for uri in ["/auth/password/callback", "/auth/nothing/callback"] {
            for verb in ["GET", "POST"] {
                let a = send(&s, verb, uri, None, json!({})).await;
                assert_eq!(a.status, 404, "{verb} {uri}: {}", a.body);
            }
        }
        let anonymous = send(&s, "POST", "/auth/password/enrol", None, json!({})).await;
        assert_eq!(anonymous.status, 403);
        let signed_in = send(&s, "POST", "/auth/password/enrol", Some(&access), json!({})).await;
        assert_eq!(signed_in.status, 404, "{}", signed_in.body);
    })
    .await;
}
