//! Sign-in safety through the real router and PostgreSQL: one failure answer for
//! every cause, the real reason in the activity list, and the rate limit.

use headla_testkit::with_env;
use headla_testkit::{ADMIN_PW, AUTHOR_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

mod common;
use common::capture::{capture, capture_at};
use common::{access_token, login, send, send_with};

#[tokio::test]
async fn unknown_email_wrong_password_and_suspended_account_get_the_same_answer() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let users = send(&s, "GET", "/users", Some(&admin), Value::Null).await;
        let editor = users.body["data"]
            .as_array()
            .and_then(|l| l.iter().find(|u| u["email"] == "editor@example.com"))
            .and_then(|u| u["id"].as_str())
            .unwrap()
            .to_string();
        let uri = format!("/users/{editor}");
        let suspend = json!({"status": "suspended"});
        let done = send(&s, "PATCH", &uri, Some(&admin), suspend).await;
        assert_eq!(done.status, 200);
        let tries = [
            ("nobody@example.com", "whatever 123"),
            ("author@example.com", "wrong password"),
            ("editor@example.com", EDITOR_PW),
            ("editor@example.com", "wrong password"),
        ];
        let mut answers = vec![];
        for (email, password) in tries {
            answers.push(login(&s, email, password).await);
        }
        let first = &answers[0];
        assert_eq!(first.status, 401);
        assert_eq!(first.body["detail"], "Incorrect email or password.");
        assert_eq!(first.body["code"], "INVALID_CREDENTIALS");
        for a in &answers {
            assert_eq!((a.status, &a.body), (first.status, &first.body));
        }
    })
    .await;
}

#[tokio::test]
async fn failed_sign_ins_show_on_the_activity_list_with_the_real_reason() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let _ = login(&s, "nobody@example.com", "secret-password-1").await;
        let _ = login(&s, "author@example.com", "secret-password-2").await;
        let list = send(
            &s,
            "GET",
            "/activity?action=login_failed",
            Some(&admin),
            Value::Null,
        )
        .await;
        let reasons: Vec<&str> = list.body["data"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|e| e["after"]["reason"].as_str())
            .collect();
        assert_eq!(reasons, vec!["wrong_password", "unknown_email"]);
        let text = list.body.to_string();
        assert!(!text.contains("secret-password"), "{text}");
    })
    .await;
}

/// Closest test: `failed_sign_ins_show_on_the_activity_list_with_the_real_reason`, which reads the reasons of sign-ins without headers; here
/// each failure brings an id and texts as long as a client can make them, and every stored column is measured (issue #1860). A header with
/// a line break never gets this far: `a_header_value_with_cr_or_nul_is_refused_and_cannot_be_made` in `http_framing.rs`.
#[tokio::test]
async fn a_failed_sign_in_stores_nothing_without_a_limit() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let (log, _turn) = capture().await;
        // The longest that fits in the body of a sign-in (64 KiB, issue #1859).
        let long = "x".repeat(60 * 1024);
        let over = "x".repeat(65);
        let long_email = format!("{long}@example.com");
        for (sent, email) in [
            (long.as_str(), long_email.as_str()),
            (over.as_str(), "nobody@example.com"),
            ("order-7.retry_2", "author@example.com"),
        ] {
            let body = json!({"email": email, "password": "wrong password"});
            let headers = [("x-request-id", sent), ("user-agent", long.as_str())];
            let refused = send_with(&s, "POST", "/auth/login", None, body, &headers).await;
            assert_eq!(refused.status, 401);
            let used = refused.header("x-request-id");
            assert_eq!(used.len(), 1);
            if sent.len() > 64 {
                assert_eq!(used[0].len(), 36, "one of Headla's: {}", used[0]);
            } else {
                assert_eq!(used[0], sent, "the client's own");
            }
            let entry: Value = sqlx::query_scalar(
                "SELECT to_jsonb(a) FROM headla_activity a WHERE action = 'login_failed' ORDER BY id DESC LIMIT 1",
            )
            .fetch_one(&env.db.pool)
            .await
            .unwrap();
            assert_eq!(entry["request_id"], json!(used[0]));
            assert_eq!(entry["user_agent"], json!("x".repeat(300)));
            for (column, value) in entry.as_object().unwrap() {
                let most = if column == "user_agent" { 300 } else { 400 };
                let size = value.as_str().map_or(value.to_string().len(), str::len);
                assert!(size <= most, "{column} holds {size} bytes");
            }
        }
        let text = log.text();
        assert_eq!(text.matches("sign-in failed").count(), 3);
        assert!(text.lines().all(|l| l.len() < 1_000), "{}", text.len());
    })
    .await;
}

/// Closest test: `a_failed_sign_in_stores_nothing_without_a_limit`, which reads the log of a refusal; a server error has a cause of its own,
/// in which the database may repeat what was sent.
#[tokio::test]
async fn the_cause_of_a_server_error_is_one_line_with_a_largest_length() {
    async fn breaks() -> headla_api::ApiResult<()> {
        let cause = format!("first\nsecond {}", "x".repeat(100 * 1024));
        Err(headla_core::ApiError::internal(cause).into())
    }
    let (log, _turn) = capture().await;
    let app = headla_api::http::middleware::api_layers(
        axum::Router::<()>::new().route("/", axum::routing::get(breaks)),
        &headla_core::AllowedOrigins::Every,
    );
    let req = axum::http::Request::new(axum::body::Body::empty());
    let answer = tower::ServiceExt::oneshot(app, req).await.unwrap();
    assert_eq!(answer.status(), 500);
    let text = log.text();
    let line = text.lines().find(|l| l.contains("first")).unwrap();
    assert!(line.contains("second xxx"), "{line}");
    assert!((2_000..2_300).contains(&line.len()), "{}", line.len());
}

/// Closest test: `the_cause_of_a_server_error_is_one_line_with_a_largest_length`, which measures its line at `info`; the span of a request
/// is written at `debug` only and stands before every line, so that line would have another length (issue #1893).
#[tokio::test]
async fn the_address_of_a_request_is_cut_in_the_debug_log_and_its_query_is_left_out() {
    let (log, _turn) = capture_at(tracing::Level::DEBUG).await;
    let app = headla_api::http::middleware::api_layers(
        axum::Router::<()>::new().route("/{*any}", axum::routing::any(|| async {})),
        &headla_core::AllowedOrigins::Every,
    );
    let long = "x".repeat(20 * 1024);
    let req = axum::http::Request::builder()
        .method(format!("M{long}").as_str())
        .uri(format!("/items/{long}?token=my-secret&more={long}"))
        .body(axum::body::Body::empty())
        .unwrap();
    let answer = tower::ServiceExt::oneshot(app, req).await.unwrap();
    assert_eq!(answer.status(), 200);
    let text = log.text();
    let line = text
        .lines()
        .find(|l| l.contains("started processing request"));
    let line = line.expect("the start of the request is in the log");
    assert!(line.contains("path=/items/xxx"), "{}", line.len());
    assert!(line.contains("method=Mxxx"), "{}", line.len());
    assert!(!text.contains("my-secret"), "the query is in the log");
    let longest = text.lines().map(str::len).max();
    assert!(longest < Some(1_000), "{longest:?}");
}

#[tokio::test]
async fn too_many_wrong_passwords_get_a_429_with_the_wait_time() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        for i in 0..5 {
            let a = login(&s, "author@example.com", "wrong password").await;
            assert_eq!(a.status, 401, "try {i}");
        }
        // The fifth wrong try locked the email (issue #749): a sixth one is refused before its password is checked.
        assert_eq!(
            login(&s, "author@example.com", "wrong password")
                .await
                .status,
            429
        );
        let locked = login(&s, "author@example.com", AUTHOR_PW).await;
        assert_eq!(locked.status, 429);
        assert_eq!(locked.body["code"], "TOO_MANY_ATTEMPTS");
        assert_eq!(
            locked.body["detail"],
            "Too many attempts. Try again in 1 minute."
        );
        assert_eq!(locked.body["instance"], "/auth/login");
        let wait: u64 = locked.retry_after.as_deref().unwrap().parse().unwrap();
        assert!((1..=60).contains(&wait), "{wait}");
        // Another account is not affected by that email's lock.
        assert_eq!(login(&s, "editor@example.com", EDITOR_PW).await.status, 200);
    })
    .await;
}

#[tokio::test]
async fn one_address_that_tries_many_emails_is_slowed_down_too() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        for i in 0..headla_core::PER_IP.free {
            let a = login(&s, &format!("user{i}@example.com"), "wrong password").await;
            assert_eq!(a.status, 401, "try {i}");
        }
        let locked = login(&s, "editor@example.com", EDITOR_PW).await;
        assert_eq!(locked.status, 429);
    })
    .await;
}
