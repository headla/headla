//! `expires` of an API token is one exact moment (issue #1384): read with its offset, kept to the microsecond, answered in UTC and
//! compared with the server's clock at every request; through the real router and PostgreSQL.
//!
//! New file: the closest test, `an_expired_token_is_refused_and_the_secret_is_stored_only_as_a_hash` in `api_tokens.rs`, moves the end
//! in the database; it is at the size limit of a function and its file has no room for the cases here.

use headla_core::time::rfc3339;
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

mod common;
use common::{access_token, send, Services};

/// Ask for a token that ends at `expires`: the status and the body of the answer.
async fn ask(s: &Services, admin: &str, expires: Value) -> (u16, Value) {
    let body = json!({"name": "Test", "role": "editor", "expires": expires});
    let made = send(s, "POST", "/tokens", Some(admin), body).await;
    (made.status, made.body)
}

fn now_micros() -> u128 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_micros()
}

#[tokio::test]
async fn the_end_is_read_with_its_offset_and_answered_in_utc() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        for (sent, kept) in [
            ("2999-12-31T23:59:59+06:30", "2999-12-31T17:29:59Z"),
            ("2999-12-31T23:59:59.250-01:00", "3000-01-01T00:59:59.25Z"),
            ("2999-12-31T10:00:00Z", "2999-12-31T10:00:00Z"),
        ] {
            let (status, body) = ask(&s, &admin, json!(sent)).await;
            assert_eq!(
                (status, &body["data"]["expires"]),
                (201, &json!(kept)),
                "{sent}"
            );
            let stored: bool = sqlx::query_scalar(
                "SELECT expires = $2::text::timestamptz FROM headla_api_tokens WHERE id = $1",
            )
            .bind(body["data"]["id"].as_str().unwrap())
            .bind(sent)
            .fetch_one(&env.db.pool)
            .await
            .unwrap();
            assert!(stored, "{sent} is another moment in the database");
        }
        let (status, body) = ask(&s, &admin, json!("")).await;
        assert_eq!((status, &body["data"]["expires"]), (201, &Value::Null));
        let listed = send(&s, "GET", "/tokens", Some(&admin), Value::Null).await;
        assert_eq!(listed.body["data"][1]["expires"], "2999-12-31T10:00:00Z");
    })
    .await;
}

#[tokio::test]
async fn a_plain_day_and_a_moment_in_the_past_are_refused() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let just_over = rfc3339(now_micros() - 1_000_000);
        for (sent, said) in [
            ("2999-12-31", "2027-12-31T23:59:59+06:30"),
            ("2999-12-31T23:59:59", "2027-12-31T23:59:59+06:30"),
            ("2001-01-01T00:00:00Z", "past"),
            (just_over.as_str(), "past"),
        ] {
            let (status, body) = ask(&s, &admin, json!(sent)).await;
            let error = &body["errors"][0];
            assert_eq!(
                (status, &error["field"]),
                (400, &json!("expires")),
                "{sent}: {body}"
            );
            assert!(
                error["message"].as_str().unwrap().contains(said),
                "{sent}: {body}"
            );
        }
    })
    .await;
}

#[tokio::test]
async fn a_token_that_ends_in_two_seconds_works_before_and_is_refused_after() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        // A busy machine may need the two seconds for the two requests alone: then nothing is proven, and another token is made.
        for _ in 0..10 {
            let end = now_micros() + 2_000_000;
            let (status, body) = ask(&s, &admin, json!(rfc3339(end))).await;
            let secret = body["data"]["secret"].as_str().unwrap_or_default();
            let read = send(&s, "GET", "/items/articles", Some(secret), Value::Null).await;
            if now_micros() >= end {
                continue;
            }
            assert_eq!((status, read.status), (201, 200), "before its end: {body}");
            let left = u64::try_from(end.saturating_sub(now_micros())).unwrap();
            tokio::time::sleep(Duration::from_micros(left + 1_000)).await;
            let late = send(&s, "GET", "/items/articles", Some(secret), Value::Null).await;
            assert_eq!(
                (late.status, &late.body["code"]),
                (401, &json!("TOKEN_EXPIRED"))
            );
            let listed = send(&s, "GET", "/tokens", Some(&admin), Value::Null).await;
            assert_eq!(listed.body["data"][0]["status"], "expired");
            return;
        }
        panic!("ten tokens ended before they could be used once");
    })
    .await;
}
