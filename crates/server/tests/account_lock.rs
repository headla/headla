//! The account lock through the real router and PostgreSQL (issue #283; OWASP ASVS 5.0.0 V6.3.1 and V6.3.2; NIST
//! SP 800-63B section 5.2.2): the settings are checked, failed sign-ins of an account are counted (a wrong password
//! and a wrong two-factor code alike), the limit locks the account for the set minutes and a locked account answers
//! like a wrong password, the lock ends on time, a reset link lifts it, an administrator lifts it and an editor
//! cannot.
//!
//! Closest existing test: `session_timeouts.rs` (settings through `PATCH /settings`, checked field by field), and
//! `mail.rs` (the reset link of a message). Both are about other settings and other messages, so this file keeps its
//! own cases; the helpers they use are reused from `common`.

mod common;

use common::api::error_fields;
use common::{access_token, mails, send, turn_on, Services};
use headla_testkit::{with_env, Env};
use headla_testkit::{ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

const EDITOR: &str = "editor@example.com";

/// The admin sets how many failures lock an account and for how many minutes.
async fn set_lock(s: &Services, admin: &str, failures: u32, minutes: u32) {
    let body = json!({"account_lock_failures": failures, "account_lock_minutes": minutes});
    let done = send(s, "PATCH", "/settings", Some(admin), body).await;
    assert_eq!(done.status, 200, "{}", done.body);
}

/// The lock of the editor, as the database holds it: (failed sign-ins, seconds until the lock ends).
async fn lock_of(env: &Env) -> (i32, i64) {
    let row: (i32, i64) = sqlx::query_as(
        "SELECT failed_sign_ins, COALESCE(EXTRACT(EPOCH FROM locked_until - now())::bigint, 0)
         FROM headla_users WHERE email = $1",
    )
    .bind(EDITOR)
    .fetch_one(&env.db.pool)
    .await
    .unwrap_or((-1, -1));
    row
}

/// The id of the editor's account.
async fn editor_id(env: &Env) -> String {
    let row: (String,) = sqlx::query_as("SELECT id FROM headla_users WHERE email = $1")
        .bind(EDITOR)
        .fetch_one(&env.db.pool)
        .await
        .unwrap_or_default();
    row.0
}

/// A wrong password for the editor, from `ip`.
async fn wrong(s: &Services, ip: &str) -> common::Answer {
    let body = json!({"email": EDITOR, "password": "not the password"});
    common::send_with(
        s,
        "POST",
        "/auth/login",
        None,
        body,
        &[("x-forwarded-for", ip)],
    )
    .await
}

/// The editor's password, from `ip`.
async fn right(s: &Services, ip: &str) -> common::Answer {
    let body = json!({"email": EDITOR, "password": EDITOR_PW});
    common::send_with(
        s,
        "POST",
        "/auth/login",
        None,
        body,
        &[("x-forwarded-for", ip)],
    )
    .await
}

fn code_of(a: &common::Answer) -> Value {
    common::code(a)
}

#[tokio::test]
async fn the_lock_settings_are_checked_and_private() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let bad = send(
            &s,
            "PATCH",
            "/settings",
            Some(&admin),
            json!({"account_lock_failures": 2, "account_lock_minutes": 1441}),
        )
        .await;
        assert_eq!(bad.status, 400, "{}", bad.body);
        let fields = error_fields(&bad.body);
        assert_eq!(fields, ["account_lock_failures", "account_lock_minutes"]);
        let text = send(
            &s,
            "PATCH",
            "/settings",
            Some(&admin),
            json!({"account_lock_failures": "ten"}),
        )
        .await;
        assert_eq!(text.status, 400, "{}", text.body);
        set_lock(&s, &admin, 3, 1).await;
        let read = send(&s, "GET", "/settings", Some(&admin), Value::Null).await;
        assert_eq!(read.body["data"]["account_lock_failures"], 3);
        assert_eq!(read.body["data"]["account_lock_minutes"], 1);
        let public = send(&s, "GET", "/settings", None, Value::Null).await;
        assert!(public.body["data"].get("account_lock_failures").is_none());
    })
    .await;
}

#[tokio::test]
async fn wrong_passwords_lock_the_account_and_a_right_one_is_refused_until_the_time_is_up() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        set_lock(&s, &admin, 3, 1).await;
        assert_eq!(wrong(&s, "10.1.0.1").await.status, 401);
        assert_eq!(wrong(&s, "10.1.0.2").await.status, 401);
        assert_eq!(lock_of(&env).await.0, 2, "two failures, from two addresses");
        let locking = wrong(&s, "10.1.0.3").await;
        assert_eq!(
            (locking.status, code_of(&locking)),
            (401, json!("INVALID_CREDENTIALS"))
        );
        let (failed, left) = lock_of(&env).await;
        assert_eq!(failed, 0);
        assert!((55..=60).contains(&left), "one minute, not {left}");
        let refused = right(&s, "10.1.0.4").await;
        assert_eq!(
            (refused.status, code_of(&refused)),
            (401, json!("INVALID_CREDENTIALS")),
            "the right password gets the answer of a wrong one"
        );
        // The time of the lock runs out: the right password works again.
        let _ = sqlx::query(
            "UPDATE headla_users SET locked_until = now() - interval '1 second' WHERE email = $1",
        )
        .bind(EDITOR)
        .execute(&env.db.pool)
        .await;
        let back = right(&s, "10.1.0.5").await;
        assert_eq!(back.status, 200, "{}", back.body);
    })
    .await;
}

#[tokio::test]
async fn the_owner_gets_a_link_that_resets_the_password_and_lifts_the_lock() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let _workers = env.mail_workers();
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        set_lock(&s, &admin, 3, 15).await;
        for ip in ["10.2.0.1", "10.2.0.2", "10.2.0.3"] {
            let _ = wrong(&s, ip).await;
        }
        let sent = mails(&env, 1).await;
        let link = sent.iter().find(|m| m.contains("set-password#token="));
        let Some(link) = link else {
            panic!(
                "no unlock link in {sent:?}; queued {:?}; lock {:?}",
                env.queued_mail().await,
                lock_of(&env).await
            )
        };
        let secret: String = link
            .split("token=")
            .nth(1)
            .unwrap_or("")
            .chars()
            .take_while(|c| c.is_ascii_hexdigit())
            .collect();
        let body = json!({"token": secret, "password": "a different one 42"});
        let done = send(&s, "POST", "/auth/password/set", None, body).await;
        assert_eq!(done.status, 204, "{}", done.body);
        assert!(lock_of(&env).await.1 <= 0, "the lock is lifted");
        let again = common::send_with(
            &s,
            "POST",
            "/auth/login",
            None,
            json!({"email": EDITOR, "password": "a different one 42"}),
            &[("x-forwarded-for", "10.2.0.9")],
        )
        .await;
        assert_eq!(again.status, 200, "{}", again.body);
    })
    .await;
}

#[tokio::test]
async fn an_administrator_lifts_a_lock_and_an_editor_cannot() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let editor = access_token(&s, EDITOR, EDITOR_PW).await;
        set_lock(&s, &admin, 3, 15).await;
        for ip in ["10.3.0.1", "10.3.0.2", "10.3.0.3"] {
            let _ = wrong(&s, ip).await;
        }
        let id = editor_id(&env).await;
        let path = format!("/users/{id}/unlock");
        let refused = send(&s, "POST", &path, Some(&editor), Value::Null).await;
        assert_eq!(refused.status, 403, "{}", refused.body);
        let read = send(
            &s,
            "GET",
            &format!("/users/{id}"),
            Some(&admin),
            Value::Null,
        )
        .await;
        assert!(
            read.body["data"]["locked_until"].is_string(),
            "{}",
            read.body
        );
        let lifted = send(&s, "POST", &path, Some(&admin), Value::Null).await;
        assert_eq!(lifted.status, 204, "{}", lifted.body);
        let read = send(
            &s,
            "GET",
            &format!("/users/{id}"),
            Some(&admin),
            Value::Null,
        )
        .await;
        assert!(read.body["data"]["locked_until"].is_null(), "{}", read.body);
        assert_eq!(right(&s, "10.3.0.9").await.status, 200);
        let logged: (i64,) = sqlx::query_as(
            "SELECT count(*) FROM headla_activity WHERE action = 'account_unlocked' AND item = $1",
        )
        .bind(&id)
        .fetch_one(&env.db.pool)
        .await
        .unwrap_or((0,));
        assert_eq!(logged.0, 1, "the lift is in the activity list");
    })
    .await;
}

#[tokio::test]
async fn a_wrong_two_factor_code_counts_against_the_account_too() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        set_lock(&s, &admin, 3, 15).await;
        let mut editor = access_token(&s, EDITOR, EDITOR_PW).await;
        let _ = turn_on(&s, &mut editor).await;
        for ip in ["10.4.0.1", "10.4.0.2", "10.4.0.3"] {
            let body = json!({"email": EDITOR, "password": EDITOR_PW, "otp": "000000"});
            let a = common::send_with(
                &s,
                "POST",
                "/auth/login",
                None,
                body,
                &[("x-forwarded-for", ip)],
            )
            .await;
            assert_eq!(a.status, 401, "{}", a.body);
        }
        assert!(
            lock_of(&env).await.1 > 0,
            "three wrong codes lock the account"
        );
        let right_password = right(&s, "10.4.0.9").await;
        assert_eq!(
            code_of(&right_password),
            json!("INVALID_CREDENTIALS"),
            "a locked account does not reveal that a code is needed"
        );
    })
    .await;
}
