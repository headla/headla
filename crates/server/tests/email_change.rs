//! Changing the email address through the real router, PostgreSQL and the job queue (OWASP
//! Authentication Cheat Sheet, "Changing A User's Registered Email Address"; ASVS 5.0.0 V7.5.1,
//! V6.3.7): the password (and a code) is asked again, the new address stays pending, the new
//! address gets a link and the old one a notice, the link applies the change once, and every
//! step is in the activity list.

mod common;

use common::links::{ask, secret_in, with_mail};
use common::{code, login, mails, send, Services};
use headla_testkit::with_env;
use headla_testkit::{ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// The actions of the activity list that start with `email_`, oldest first.
async fn email_actions(s: &Services, admin: &str) -> Vec<String> {
    let list = send(
        s,
        "GET",
        "/activity?limit=100&sort=id",
        Some(admin),
        Value::Null,
    )
    .await;
    list.body["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|e| e["action"].as_str())
        .filter(|a| a.starts_with("email_"))
        .map(String::from)
        .collect()
}

#[tokio::test]
async fn a_wrong_password_or_a_bad_address_changes_and_sends_nothing() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let token = common::access_token(&s, "editor@example.com", EDITOR_PW).await;
        let wrong = send(
            &s,
            "POST",
            "/auth/email/change",
            Some(&token),
            ask("new@example.com", "wrong password 1"),
        )
        .await;
        assert_eq!(
            (wrong.status, wrong.body["errors"][0]["field"].clone()),
            (400, json!("password"))
        );
        for bad in ["a b@c", "x@", "new@example.com\r\nBcc: z@z.zz"] {
            let a = send(
                &s,
                "POST",
                "/auth/email/change",
                Some(&token),
                ask(bad, EDITOR_PW),
            )
            .await;
            assert_eq!(
                (a.status, a.body["errors"][0]["field"].clone()),
                (400, json!("email")),
                "{bad:?}"
            );
        }
        let same = send(
            &s,
            "POST",
            "/auth/email/change",
            Some(&token),
            ask("EDITOR@example.com", EDITOR_PW),
        )
        .await;
        assert_eq!(same.status, 400);
        assert!(env.queued_mail().await.is_empty(), "nothing was queued");
        let anon = send(
            &s,
            "POST",
            "/auth/email/change",
            None,
            ask("n@example.com", EDITOR_PW),
        )
        .await;
        assert_eq!(anon.status, 403, "a person must be signed in");
    })
    .await;
}

const NEW: &str = "new.editor@example.com";

/// POST `path` with `body`, signed in as `token`.
async fn post(s: &Services, path: &str, token: Option<&str>, body: Value) -> common::Answer {
    send(s, "POST", path, token, body).await
}

/// The editor asks to change the address to `NEW`; the two messages that follow.
async fn asked(env: &headla_testkit::Env, s: &Services, token: &str) -> (String, String) {
    let a = post(
        s,
        "/auth/email/change",
        Some(token),
        ask(" New.Editor@Example.com ", EDITOR_PW),
    )
    .await;
    assert_eq!(a.status, 200, "{}", a.body);
    assert_eq!(a.body["data"]["pending_email"], NEW);
    let sent = mails(env, 2).await;
    let find = |to: &str| {
        sent.iter()
            .find(|m| m.contains(to))
            .cloned()
            .unwrap_or_default()
    };
    (find(&format!("To: {NEW}")), find("To: editor@example.com"))
}

#[tokio::test]
async fn a_request_keeps_the_address_pending_asks_the_new_one_and_tells_the_old_one() {
    with_env(true, |env| async move {
        let (s, workers, token) = with_mail(&env, "editor@example.com", EDITOR_PW).await;
        // PATCH /users/me does not change an address any more.
        let own = json!({"email": "sneaky@example.com"});
        let patch = send(&s, "PATCH", "/users/me", Some(&token), own).await;
        assert_eq!(
            (patch.status, patch.body["errors"][0]["field"].clone()),
            (400, json!("email"))
        );
        let (confirm, notice) = asked(&env, &s, &token).await;
        // Nothing has changed: the old address still signs in, the new one does not.
        let me = send(&s, "GET", "/users/me", Some(&token), Value::Null).await;
        assert_eq!(me.body["data"]["email"], "editor@example.com");
        assert_eq!(login(&s, NEW, EDITOR_PW).await.status, 401);
        assert!(confirm.contains("/admin/confirm-email#token="), "{confirm}");
        assert!(
            notice.contains(NEW) && !notice.contains("token="),
            "{notice}"
        );
        assert_eq!(secret_in(&confirm).len(), 64, "a long random secret");
        workers.stop().await;
    })
    .await;
}

#[tokio::test]
async fn the_link_applies_the_change_once_and_the_old_address_is_told() {
    with_env(true, |env| async move {
        let (s, workers, token) = with_mail(&env, "editor@example.com", EDITOR_PW).await;
        let secret = secret_in(&asked(&env, &s, &token).await.0);
        let confirm = |t: String| post(&s, "/auth/email/confirm", None, json!({ "token": t }));
        let wrong = confirm("0".repeat(64)).await;
        assert_eq!((wrong.status, code(&wrong)), (401, json!("INVALID_TOKEN")));
        let done = confirm(secret.clone()).await;
        assert_eq!(done.status, 200, "{}", done.body);
        assert_eq!(done.body["data"]["email"], NEW);
        let again = confirm(secret).await;
        assert_eq!((again.status, code(&again)), (401, json!("INVALID_TOKEN")));
        assert_eq!(login(&s, NEW, EDITOR_PW).await.status, 200);
        assert_eq!(login(&s, "editor@example.com", EDITOR_PW).await.status, 401);
        // The old address is told it happened, and both steps are in the activity list.
        let all = mails(&env, 3).await;
        let told = all
            .iter()
            .any(|m| m.contains("To: editor@example.com") && m.contains("was changed"));
        assert!(told, "{all:?}");
        let admin = common::access_token(&s, "admin@example.com", ADMIN_PW).await;
        let actions = email_actions(&s, &admin).await;
        assert_eq!(actions, ["email_change_requested", "email_changed"]);
        workers.stop().await;
    })
    .await;
}
