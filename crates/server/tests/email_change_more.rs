//! Changing the email address, the rest: a link of another kind is no email change, a newer
//! request replaces the older one, and with two-factor sign-in on a code is asked for too (OWASP
//! Authentication Cheat Sheet, "Changing A User's Registered Email Address").

mod common;

use common::links::{ask, secret_in, with_mail};
use common::{mails, next_code, send, turn_on};
use headla_testkit::with_env;
use headla_testkit::EDITOR_PW;
use serde_json::json;
use std::sync::Arc;

/// POST /auth/email/confirm with `token`.
async fn confirm(s: &common::Services, token: &str) -> common::Answer {
    send(
        s,
        "POST",
        "/auth/email/confirm",
        None,
        json!({ "token": token }),
    )
    .await
}

#[tokio::test]
async fn a_link_of_another_kind_is_not_an_email_change() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let workers = env.mail_workers();
        let forgot = json!({"email": "editor@example.com"});
        let asked = send(&s, "POST", "/auth/password/forgot", None, forgot).await;
        assert_eq!(asked.status, 202);
        let reset = secret_in(&mails(&env, 1).await.first().cloned().unwrap_or_default());
        assert_eq!(confirm(&s, &reset).await.status, 401);
        // The reset link was not used up by that: it still sets a password.
        let set = json!({"token": reset, "password": "a fine long passphrase"});
        assert_eq!(
            send(&s, "POST", "/auth/password/set", None, set)
                .await
                .status,
            204
        );
        workers.stop().await;
    })
    .await;
}

#[tokio::test]
async fn a_newer_request_replaces_the_older_one() {
    with_env(true, |env| async move {
        let (s, workers, token) = with_mail(&env, "editor@example.com", EDITOR_PW).await;
        for to in ["first@example.com", "second@example.com"] {
            let a = send(
                &s,
                "POST",
                "/auth/email/change",
                Some(&token),
                ask(to, EDITOR_PW),
            )
            .await;
            assert_eq!(a.status, 200, "{}", a.body);
        }
        let sent = mails(&env, 4).await;
        let secret_for = |who: &str| {
            let m = sent
                .iter()
                .find(|m| m.contains(&format!("To: {who}")) && m.contains("confirm-email"));
            secret_in(m.map(String::as_str).unwrap_or(""))
        };
        let (first, second) = (
            secret_for("first@example.com"),
            secret_for("second@example.com"),
        );
        assert_eq!(
            confirm(&s, &first).await.status,
            401,
            "the older request was replaced"
        );
        let new = confirm(&s, &second).await;
        assert_eq!(new.status, 200, "{}", new.body);
        workers.stop().await;
    })
    .await;
}

#[tokio::test]
async fn with_two_factor_on_a_code_is_asked_for_too() {
    with_env(true, |env| async move {
        let (s, workers, mut token) = with_mail(&env, "editor@example.com", EDITOR_PW).await;
        let (secret, _codes) = turn_on(&s, &mut token).await;
        let no_code = send(&s, "POST", "/auth/email/change", Some(&token), ask("n@example.com", EDITOR_PW)).await;
        assert_eq!((no_code.status, no_code.body["errors"][0]["field"].clone()), (400, json!("code")));
        let wrong = json!({"new_email": "n@example.com", "password": EDITOR_PW, "code": "000000"});
        assert_eq!(send(&s, "POST", "/auth/email/change", Some(&token), wrong).await.status, 400);
        let right = json!({"new_email": "n@example.com", "password": EDITOR_PW, "code": next_code(&env, &secret).await});
        let ok = send(&s, "POST", "/auth/email/change", Some(&token), right).await;
        assert_eq!(ok.status, 200, "{}", ok.body);
        workers.stop().await;
    })
    .await;
}
