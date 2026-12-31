//! Session timeouts and re-authentication through the real router and PostgreSQL (OWASP Session
//! Management Cheat Sheet, "Session Expiration"; ASVS 5.0.0 V7.3.1, V7.3.2, V7.2.4, V7.4.3): an idle
//! session ends, a session past its absolute time ends even though it keeps refreshing, the
//! limits come from the settings, and a re-authentication replaces the refresh token.

mod common;

use common::api::error_fields;
use common::{code, me, send, send_with, sign_in, Services};
use headla_testkit::{with_env, Env};
use headla_testkit::{ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

/// The headers of a browser that sends this cookie (`name=value`) from the admin itself.
fn with(cookie: &str) -> Vec<(&str, &str)> {
    vec![("x-headla-csrf", "1"), ("cookie", cookie)]
}

/// Refresh through the body, as a script does.
async fn refresh(s: &Services, token: &str) -> common::Answer {
    let body = json!({"refresh_token": token});
    send_with(s, "POST", "/auth/refresh", None, body, &[]).await
}

/// Make everything about sessions older by running `set` (SQL after `UPDATE headla_sessions SET`).
async fn age(env: &Env, set: &str) {
    let sql = format!("UPDATE headla_sessions SET {set}");
    let _ = sqlx::query(sqlx::AssertSqlSafe(sql))
        .execute(&env.db.pool)
        .await;
}

async fn absolute_hours(env: &Env) -> f64 {
    let row: (f64,) = sqlx::query_as(
        "SELECT extract(epoch FROM absolute_until - now())::float8 / 3600 FROM headla_sessions LIMIT 1",
    )
    .fetch_one(&env.db.pool)
    .await
    .unwrap_or((0.0,));
    row.0
}

#[tokio::test]
async fn an_idle_session_ends_on_the_server_for_both_its_tokens() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let t = sign_in(&s, "editor@example.com", EDITOR_PW, "curl/8").await;
        assert_eq!(me(&s, &t.access).await.status, 200);
        age(&env, "last_active = now() - interval '25 hours'").await;
        let a = me(&s, &t.access).await;
        assert_eq!(
            (a.status, code(&a)),
            (401, json!("INVALID_TOKEN")),
            "although the JWT has not expired"
        );
        let r = refresh(&s, &t.refresh).await;
        assert_eq!((r.status, code(&r)), (401, json!("TOKEN_EXPIRED")));
    })
    .await;
}

#[tokio::test]
async fn activity_inside_the_idle_timeout_keeps_a_session_going() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let t = sign_in(&s, "editor@example.com", EDITOR_PW, "curl/8").await;
        age(
            &env,
            "last_active = now() - interval '23 hours', expires = now() + interval '1 hour'",
        )
        .await;
        assert_eq!(me(&s, &t.access).await.status, 200, "23 hours is inside 24");
        let r = refresh(&s, &t.refresh).await;
        assert_eq!(r.status, 200, "{}", r.body);
    })
    .await;
}

#[tokio::test]
async fn a_session_past_its_absolute_time_ends_even_after_refreshing() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let t = sign_in(&s, "editor@example.com", EDITOR_PW, "curl/8").await;
        let hours = absolute_hours(&env).await;
        assert!(
            (hours - 720.0).abs() < 0.1,
            "30 days from sign-in, not {hours} hours"
        );
        // Refreshing does not move the absolute end.
        let r = refresh(&s, &t.refresh).await;
        let next = r.body["data"]["refresh_token"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let access = r.body["data"]["access_token"]
            .as_str()
            .unwrap_or("")
            .to_string();
        assert!((absolute_hours(&env).await - hours).abs() < 0.01);
        // The end comes; the person was active all along.
        age(
            &env,
            "absolute_until = now() - interval '1 minute', last_active = now()",
        )
        .await;
        let a = me(&s, &access).await;
        assert_eq!((a.status, code(&a)), (401, json!("INVALID_TOKEN")));
        let again = refresh(&s, &next).await;
        assert_eq!((again.status, code(&again)), (401, json!("TOKEN_EXPIRED")));
    })
    .await;
}

#[tokio::test]
async fn without_keep_me_signed_in_the_absolute_time_is_twelve_hours() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let body = json!({"email": "editor@example.com", "password": EDITOR_PW, "remember": false});
        let a = send_with(&s, "POST", "/auth/login", None, body, &[]).await;
        assert_eq!(a.status, 200);
        let hours = absolute_hours(&env).await;
        assert!((hours - 12.0).abs() < 0.05, "{hours}");
        let (persistent,): (bool,) =
            sqlx::query_as("SELECT persistent FROM headla_sessions LIMIT 1")
                .fetch_one(&env.db.pool)
                .await
                .unwrap_or((true,));
        assert!(!persistent);
    })
    .await;
}

#[tokio::test]
async fn the_timeouts_are_settings_that_an_administrator_changes_and_that_are_checked() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = common::access_token(&s, "admin@example.com", ADMIN_PW).await;
        let patch = |v: Value| {
            let (s, admin) = (s.clone(), admin.clone());
            async move { send(&s, "PATCH", "/settings", Some(&admin), v).await }
        };
        let bad = patch(json!({"session_idle_hours": 0, "session_absolute_days": 400})).await;
        assert_eq!(bad.status, 400, "{}", bad.body);
        let fields = error_fields(&bad.body);
        assert_eq!(fields, ["session_idle_hours", "session_absolute_days"]);
        let ok = patch(json!({"session_idle_hours": 2, "session_absolute_days": 3,
                              "session_unremembered_hours": 1}))
        .await;
        assert_eq!(ok.status, 200, "{}", ok.body);
        assert_eq!(ok.body["data"]["session_idle_hours"], 2);
        let read = send(&s, "GET", "/settings", Some(&admin), Value::Null).await;
        assert_eq!(read.body["data"]["session_absolute_days"], 3);
        let public = send(&s, "GET", "/settings", None, Value::Null).await;
        assert!(
            public.body["data"].get("session_idle_hours").is_none(),
            "private settings"
        );
    })
    .await;
}

#[tokio::test]
async fn a_password_change_replaces_the_refresh_token_of_this_session() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let t = sign_in(&s, "editor@example.com", EDITOR_PW, "curl/8").await;
        let body = json!({"current_password": EDITOR_PW, "new_password": "a different one 42"});
        let done = send(&s, "POST", "/auth/password/change", Some(&t.access), body).await;
        assert_eq!(done.status, 200, "{}", done.body);
        assert_eq!(
            refresh(&s, &t.refresh).await.status,
            401,
            "the old refresh token is dead"
        );
        let new = done.body["data"]["refresh_token"].as_str().unwrap_or("");
        assert_eq!(refresh(&s, new).await.status, 200);
        let _ = env;
    })
    .await;
}

#[tokio::test]
async fn a_browser_gets_the_new_cookie_after_a_re_authentication_and_the_old_one_stops() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services_at("https://cms.example.com"));
        let login =
            json!({"email": "editor@example.com", "password": EDITOR_PW, "session": "cookie"});
        let jar = [("x-headla-csrf", "1")];
        let a = send_with(&s, "POST", "/auth/login", None, login, &jar).await;
        let old = a
            .first("set-cookie")
            .split(';')
            .next()
            .unwrap_or("")
            .to_string();
        let access = a.body["data"]["access_token"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let body = json!({"current_password": EDITOR_PW, "new_password": "a different one 42"});
        let h = [("cookie", old.as_str())];
        let done = send_with(&s, "POST", "/auth/password/change", Some(&access), body, &h).await;
        assert_eq!(done.status, 200, "{}", done.body);
        let new = done
            .first("set-cookie")
            .split(';')
            .next()
            .unwrap_or("")
            .to_string();
        assert!(
            new.starts_with("__Host-headla_refresh=") && new != old,
            "{new}"
        );
        assert!(
            done.body["data"].get("refresh_token").is_none(),
            "a browser never sees the token"
        );
        let dead = send_with(&s, "POST", "/auth/refresh", None, json!({}), &with(&old)).await;
        assert_eq!(dead.status, 401);
        let live = send_with(&s, "POST", "/auth/refresh", None, json!({}), &with(&new)).await;
        assert_eq!(live.status, 200, "{}", live.body);
        let _ = env;
    })
    .await;
}
