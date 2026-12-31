//! `/auth/refresh` and `/auth/logout` at the edge, through the real router (issue #627; OWASP ASVS 5.0.0 V2.4.1, V6.3.1).
//! Both are counted per address on the general limit, and refresh tokens they do not know lock the address in the scope
//! `renewal`; a locked address is refused before its token is looked up, so a right guess is refused too. Requests without a
//! known address share one stricter key on both limits.
//!
//! Closest test: `the_ping_and_the_token_endpoints_are_not_counted` in `edge.rs`, which set up the same edge and asserted the
//! old rule (these paths were not counted); it is replaced by the first test here. `edge.rs` is at the size limit, so its edge
//! helper moved to `common/edge.rs` and these tests are a file of their own.

mod common;

use common::edge::{edge, on_both_stores, via, without_address};
use common::known_tokens::{known_tokens_refused, with_token};
use common::{send_via, sign_in, Answer, Services, Via, FIREFOX};
use headla_core::{PER_EMAIL, PER_IP};
use headla_testkit::wait::together;
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{json, Value};
use std::sync::Arc;

const PEER: &str = "203.0.113.9:5000";
const OTHER: &str = "198.51.100.7:5000";

async fn read(s: &Services, v: &Via) -> Answer {
    send_via(s, v, ("GET", "/items/articles"), (None, Value::Null), &[]).await
}

/// `n` made-up refresh tokens from `v`, half to each token route; each must be refused as not known (401).
async fn guesses(s: &Services, v: &Via, n: u32) {
    for i in 0..n {
        let uri = if i % 2 == 0 {
            "/auth/refresh"
        } else {
            "/auth/logout"
        };
        let a = with_token(s, v, uri, &format!("a guess {i}")).await;
        assert_eq!(a.status, 401, "guess {i}: {}", a.body);
    }
}

#[tokio::test]
async fn the_token_endpoints_count_on_the_general_limit_and_the_ping_does_not() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let e = edge(&s, "", (1, 2), 6_000);
        let (v, other) = (via(&e, PEER), via(&e, OTHER));
        let ping = || send_via(&s, &v, ("GET", "/server/ping"), (None, Value::Null), &[]);
        for n in 0..2 {
            let a = with_token(&s, &v, "/auth/refresh", "made up").await;
            assert_eq!(a.status, 401, "refresh {n}: {}", a.body);
            assert_eq!(ping().await.status, 200);
        }
        let over = with_token(&s, &v, "/auth/refresh", "made up").await;
        assert_eq!(over.status, 429, "{}", over.body);
        assert!(!over.first("retry-after").is_empty());
        let out = with_token(&s, &v, "/auth/logout", "made up").await;
        assert_eq!(out.status, 429, "{}", out.body);
        let elsewhere = with_token(&s, &other, "/auth/refresh", "made up").await;
        assert_eq!(elsewhere.status, 401, "{}", elsewhere.body);
        for _ in 0..4 {
            assert_eq!(ping().await.status, 200);
        }
    })
    .await;
}

// Issues #751 and #853 extend this test (its setup is the lock it checks) with known tokens before the run of unknown ones.
#[tokio::test]
async fn a_locked_address_is_refused_before_the_token_is_looked_up() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let e = edge(&s, "", (0, 0), 6_000);
        let (v, other) = (via(&e, PEER), via(&e, OTHER));
        known_tokens_refused(&env, &s, (&v, &other)).await;
        guesses(&s, &v, PER_IP.free).await;
        let right = sign_in(&s, "admin@example.com", ADMIN_PW, FIREFOX).await;
        let locked = with_token(&s, &v, "/auth/refresh", &right.refresh).await;
        assert_eq!(locked.status, 429, "a right token too: {}", locked.body);
        assert!(!locked.first("retry-after").is_empty());
        let fine = with_token(&s, &other, "/auth/refresh", &right.refresh).await;
        assert_eq!(fine.status, 200, "not used while locked: {}", fine.body);
        let body = json!({"email": "admin@example.com", "password": ADMIN_PW});
        let login = send_via(&s, &v, ("POST", "/auth/login"), (None, body), &[]).await;
        assert_eq!(
            login.status, 200,
            "signing in has its own limits: {}",
            login.body
        );
    })
    .await;
}

#[tokio::test]
async fn a_locked_browser_keeps_its_cookie_and_a_locked_logout_still_clears_it() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let e = edge(&s, "", (0, 0), 6_000);
        let v = via(&e, PEER);
        guesses(&s, &v, PER_IP.free).await;
        let right = sign_in(&s, "admin@example.com", ADMIN_PW, FIREFOX).await;
        let cookie = format!("headla_refresh={}", right.refresh);
        let jar = [("cookie", cookie.as_str()), ("x-headla-csrf", "1")];
        let renew = send_via(&s, &v, ("POST", "/auth/refresh"), (None, json!({})), &jar).await;
        assert_eq!(renew.status, 429, "{}", renew.body);
        assert!(renew.header("set-cookie").is_empty(), "the cookie stays");
        let out = send_via(&s, &v, ("POST", "/auth/logout"), (None, json!({})), &jar).await;
        assert_eq!(out.status, 429, "{}", out.body);
        let removed = out.first("set-cookie");
        assert!(removed.starts_with("headla_refresh=;"), "{removed}");
        assert!(removed.contains("Max-Age=0"), "{removed}");
        assert_eq!(out.first("clear-site-data"), "\"storage\"");
        // The session itself was not looked up: it still renews from an address that is not locked.
        let other = via(&e, OTHER);
        let later = with_token(&s, &other, "/auth/refresh", &right.refresh).await;
        assert_eq!(later.status, 200, "{}", later.body);
    })
    .await;
}

/// Issue #749. Closest test: `a_locked_browser_keeps_its_cookie_and_a_locked_logout_still_clears_it` above, which sends cookies
/// that hold a token; a request with no token or a failed cross-site check takes an attempt before that is known, and must give
/// it back, so a signed-out browser never locks its address.
#[tokio::test]
async fn requests_that_look_up_no_token_count_nothing() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let e = edge(&s, "", (0, 0), 6_000);
        let v = via(&e, PEER);
        let no_csrf = [("cookie", "headla_refresh=made-up")];
        for i in 0..=PER_IP.free {
            for uri in ["/auth/refresh", "/auth/logout"] {
                let empty = send_via(&s, &v, ("POST", uri), (None, json!({})), &[]).await;
                let cross = send_via(&s, &v, ("POST", uri), (None, json!({})), &no_csrf).await;
                assert_ne!(empty.status, 429, "{uri} {i}: {}", empty.body);
                assert_ne!(cross.status, 429, "{uri} {i}: {}", cross.body);
            }
        }
        let right = sign_in(&s, "admin@example.com", ADMIN_PW, FIREFOX).await;
        let renewed = with_token(&s, &v, "/auth/refresh", &right.refresh).await;
        assert_eq!(renewed.status, 200, "{}", renewed.body);
    })
    .await;
}

/// Issue #749. Closest test: `a_locked_address_is_refused_before_the_token_is_looked_up` above, which sends its guesses one after
/// another on memory only; a burst must meet the count while the first guesses are still being looked up, on both stores.
#[tokio::test]
async fn fifty_guesses_at_once_get_no_more_answers_than_guesses_one_by_one() {
    with_env(true, |env| async move {
        for (store, s) in on_both_stores(&env).await {
            let e = edge(&s, "", (0, 0), 6_000);
            let v = via(&e, PEER);
            let all = (0..50).map(|i| {
                let uri = if i % 2 == 0 {
                    "/auth/refresh"
                } else {
                    "/auth/logout"
                };
                let body = json!({ "refresh_token": format!("a guess {i}") });
                send_via(&s, &v, ("POST", uri), (None, body), &[])
            });
            // Both stores look the tokens up in the real test database, so each look-up waits on it and the 50 requests
            // overlap on memory too. Only the Redis run also waits on the count itself, so it alone shows a burst that
            // meets the counter between its requests (review of issue #749, #831).
            let answers = together(all).await;
            let looked_up: Vec<u16> = answers
                .iter()
                .map(|a| a.status)
                .filter(|s| *s != 429)
                .collect();
            // The issue's bound: at most the free guesses are looked up; the one that would go over them is refused.
            assert_eq!(looked_up, vec![401; PER_IP.free as usize], "{store}");
            let right = sign_in(&s, "admin@example.com", ADMIN_PW, FIREFOX).await;
            let locked = with_token(&s, &v, "/auth/refresh", &right.refresh).await;
            assert_eq!(locked.status, 429, "{store}: {}", locked.body);
        }
    })
    .await;
}

#[tokio::test]
async fn refresh_without_a_known_address_is_locked_after_fewer_unknown_tokens() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let e = edge(&s, "", (0, 0), 6_000);
        let nowhere = without_address(&e);
        guesses(&s, &nowhere, PER_EMAIL.free).await;
        let over = with_token(&s, &nowhere, "/auth/refresh", "one more").await;
        assert_eq!(over.status, 429, "{}", over.body);
        let known = with_token(&s, &via(&e, PEER), "/auth/refresh", "one more").await;
        assert_eq!(known.status, 401, "a known address keeps its own count");
    })
    .await;
}

#[tokio::test]
async fn requests_without_a_known_address_share_half_the_general_limit() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let e = edge(&s, "", (4, 4), 6_000);
        let nowhere = without_address(&e);
        for _ in 0..2 {
            assert_eq!(read(&s, &nowhere).await.status, 200);
        }
        assert_eq!(read(&s, &nowhere).await.status, 429, "half of 4, shared");
        let known = via(&e, PEER);
        for _ in 0..4 {
            assert_eq!(read(&s, &known).await.status, 200);
        }
    })
    .await;
}

/// Issue #750. Closest test: `a_locked_address_is_refused_before_the_token_is_looked_up`, which guesses from one address
/// through `guesses`; here every guess comes from a new address of one IPv6 /64, and they must lock as one address.
#[tokio::test]
async fn wrong_renewals_from_many_addresses_of_one_ipv6_64_lock_them_all() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let e = edge(&s, "", (0, 0), 6_000);
        for i in 0..PER_IP.free {
            let peer: &'static str = format!("[2001:db8:7:7::{:x}]:5000", i + 1).leak();
            let a = with_token(&s, &via(&e, peer), "/auth/refresh", "a guess").await;
            assert_eq!(a.status, 401, "guess {i} from {peer}: {}", a.body);
        }
        let next = via(&e, "[2001:db8:7:7:ffff::1]:5000");
        let over = with_token(&s, &next, "/auth/refresh", "one more").await;
        assert_eq!(over.status, 429, "{}", over.body);
        assert!(!over.first("retry-after").is_empty());
        let other = via(&e, "[2001:db8:7:8::1]:5000");
        let fine = with_token(&s, &other, "/auth/refresh", "one more").await;
        assert_eq!(
            fine.status, 401,
            "another /64 keeps its own count: {}",
            fine.body
        );
    })
    .await;
}
