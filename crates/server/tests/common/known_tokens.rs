//! Real refresh tokens that the token routes refuse for what happened to their session (issues #751 and #853), sent through the
//! edge on PostgreSQL. None of them may count toward the address's limit: the caller sends the address's free unknown tokens
//! afterwards, so a single count among them shows up as a lock one guess too early.
//!
//! Moved out of `edge_renewal.rs` (issue #853) because that file is at the size limit; its test
//! `a_locked_address_is_refused_before_the_token_is_looked_up` still runs these steps first.

use super::{send_via, sign_in, Answer, Services, Via, FIREFOX};
use headla_testkit::ADMIN_PW;
use serde_json::{json, Value};

/// `token` in the body of `uri`.
pub async fn with_token(s: &Services, v: &Via, uri: &str, token: &str) -> Answer {
    let body = json!({ "refresh_token": token });
    send_via(s, v, ("POST", uri), (None, body), &[]).await
}

/// `token` as the web admin's cookie on `/auth/refresh`, from the browser that signed in (`FIREFOX`).
async fn with_cookie(s: &Services, v: &Via, token: &str) -> Answer {
    let jar = format!("headla_refresh={token}");
    let headers = [
        ("cookie", jar.as_str()),
        ("x-headla-csrf", "1"),
        ("user-agent", FIREFOX),
    ];
    send_via(s, v, ("POST", "/auth/refresh"), (None, json!({})), &headers).await
}

async fn admin(s: &Services) -> String {
    sign_in(s, "admin@example.com", ADMIN_PW, FIREFOX)
        .await
        .refresh
}

/// A new session's refresh token, and its token after it was renewed from `other`.
async fn renewed(s: &Services, other: &Via) -> (String, String) {
    let old = admin(s).await;
    let renewed = with_token(s, other, "/auth/refresh", &old).await;
    assert_eq!(renewed.status, 200, "{}", renewed.body);
    let next = renewed.body["data"]["refresh_token"].as_str();
    (old, next.unwrap_or_default().to_string())
}

/// Every kind of known token, each refused from `v` and counting nothing; `other` renews the sessions the tokens come from.
pub async fn known_tokens_refused(
    env: &headla_testkit::Env,
    s: &Services,
    (v, other): (&Via, &Via),
) {
    ended_tokens_refused(env, s, v).await;
    for n in 0..3 {
        let (old, _) = renewed(s, other).await;
        let uri = ["/auth/refresh", "/auth/logout"][n % 2];
        let a = with_token(s, v, uri, &old).await;
        assert_eq!(a.status, 401, "replaced token {n} at {uri}: {}", a.body);
    }
    // Issue #853: a token two renewals old (a stale tab, a restored browser profile).
    let (stale, next) = renewed(s, other).await;
    assert_eq!(
        with_token(s, other, "/auth/refresh", &next).await.status,
        200
    );
    let a = with_token(s, v, "/auth/refresh", &stale).await;
    assert_eq!(a.status, 401, "two renewals old: {}", a.body);
    replaced_cookies_refused(env, s, (v, other)).await;
}

/// 25 sessions ended by a raise of their person's version (what a role change for many members does), each sent twice: the first
/// refusal removes the session, and issue #853 asks that the second (another tab, a client that retries) counts nothing either.
async fn ended_tokens_refused(env: &headla_testkit::Env, s: &Services, v: &Via) {
    let mut ended = Vec::new();
    for _ in 0..25 {
        ended.push(admin(s).await);
    }
    let raise = "UPDATE headla_users SET token_version = token_version + 1 WHERE email = 'admin@example.com'";
    sqlx::query(raise).execute(&env.db.pool).await.unwrap();
    for round in ["first", "second"] {
        for (n, token) in ended.iter().enumerate() {
            let a = with_token(s, v, "/auth/refresh", token).await;
            assert_eq!(
                a.status, 401,
                "{round} use of ended session {n}: {}",
                a.body
            );
        }
    }
}

/// Issue #853, on PostgreSQL: a replaced cookie's raced use gives an access token once, and its second use is refused; a replaced
/// cookie sent after the grace is refused. Neither refusal counts.
async fn replaced_cookies_refused(
    env: &headla_testkit::Env,
    s: &Services,
    (v, other): (&Via, &Via),
) {
    let (raced, _) = renewed(s, other).await;
    let first = with_cookie(s, v, &raced).await;
    assert_eq!(first.status, 200, "the raced use: {}", first.body);
    let again = with_cookie(s, v, &raced).await;
    assert_eq!(again.status, 401, "a second raced use: {}", again.body);
    let (late, _) = renewed(s, other).await;
    let past = "UPDATE headla_sessions SET previous_until = now() - interval '1 second' WHERE previous_until IS NOT NULL";
    sqlx::query(past).execute(&env.db.pool).await.unwrap();
    let a = with_cookie(s, v, &late).await;
    assert_eq!(
        a.status, 401,
        "a replaced cookie after the grace: {}",
        a.body
    );
    assert_eq!(super::code(&a), Value::from("INVALID_TOKEN"));
}
