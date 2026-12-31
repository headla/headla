//! `/auth/refresh` and `/auth/logout` from an address many people share (issue #831, the review of issue #749): a request
//! that sends no token, or fails the cross-site check, looks nothing up, so it takes no attempt at all. Before, it took one
//! and gave it back, and on an address one failure short of its lock that attempt locked the address for a moment.
//!
//! A real renewal still takes its attempt before its look-up: on an address one failure short of its lock, that attempt
//! locks the address until the look-up gives it back, so a request that comes in that moment may get 429 (the price of
//! counting before the look-up, docs/auth-security.md). The test therefore checks what holds in every order: requests
//! with no token sent at once never get 429 by themselves, never block a real renewal, and leave the count where it was.
//!
//! Closest test: `requests_that_look_up_no_token_count_nothing` in `edge_renewal.rs`, which sends such requests one after
//! another on memory only, where the moment never shows. This one sends them at once, next to a real renewal, on both
//! stores; `edge_renewal.rs` is near the size limit, so it is a file of its own.

mod common;

use common::edge::{edge, on_both_stores, via};
use common::{send_via, sign_in, Answer, Services, Via, FIREFOX};
use headla_core::PER_IP;
use headla_testkit::wait::together;
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::json;

const PEER: &str = "203.0.113.9:5000";

/// The requests that look no token up: per path, one with no token and one that fails the cross-site check.
const NO_TOKEN: usize = 4;

/// Send the requests with no token at once, with a real renewal at `real` among them (None: no real renewal), and give the
/// answers of the requests with no token and of the real renewal.
async fn one_round(s: &Services, v: &Via, real: Option<usize>) -> (Vec<Answer>, Option<Answer>) {
    let no_csrf: &[(&str, &str)] = &[("cookie", "headla_refresh=made-up")];
    let mut all = Vec::new();
    for uri in ["/auth/refresh", "/auth/logout"] {
        for headers in [&[][..], no_csrf] {
            all.push(send_via(s, v, ("POST", uri), (None, json!({})), headers));
        }
    }
    if let Some(at) = real {
        let right = sign_in(s, "admin@example.com", ADMIN_PW, FIREFOX).await;
        let body = json!({ "refresh_token": right.refresh });
        all.insert(
            at,
            send_via(s, v, ("POST", "/auth/refresh"), (None, body), &[]),
        );
    }
    let mut answers = together(all).await;
    let renewed = real.map(|at| answers.remove(at));
    (answers, renewed)
}

#[tokio::test]
async fn requests_with_no_token_never_lock_a_shared_address_in_any_order() {
    with_env(true, |env| async move {
        for (store, s) in on_both_stores(&env).await {
            let e = edge(&s, "", (0, 0), 6_000);
            let v = via(&e, PEER);
            for i in 1..PER_IP.free {
                let body = json!({ "refresh_token": format!("a guess {i}") });
                let a = send_via(&s, &v, ("POST", "/auth/refresh"), (None, body), &[]).await;
                assert_eq!(a.status, 401, "{store} guess {i}: {}", a.body);
            }
            let (alone, _) = one_round(&s, &v, None).await;
            for a in &alone {
                assert_ne!(a.status, 429, "{store}, no real renewal: {}", a.body);
            }
            // The real renewal first, between each pair, and last: the answer must not hang on the order of polling.
            for at in 0..=NO_TOKEN {
                let (others, renewed) = one_round(&s, &v, Some(at)).await;
                assert_eq!(others.len(), NO_TOKEN, "{store}, renewal at {at}");
                let (status, body) = renewed.map(|a| (a.status, a.body)).unzip();
                assert_eq!(status, Some(200), "{store}, renewal at {at}: {body:?}");
            }
            // Nothing above was counted and every brief lock was lifted: one more guess is the last free one.
            let body = json!({ "refresh_token": "the last free guess" });
            let a = send_via(&s, &v, ("POST", "/auth/refresh"), (None, body), &[]).await;
            assert_eq!(a.status, 401, "{store} last free guess: {}", a.body);
            let a = send_via(&s, &v, ("POST", "/auth/refresh"), (None, json!({})), &[]).await;
            assert_eq!(
                a.status, 429,
                "{store}: the address is locked now: {}",
                a.body
            );
        }
    })
    .await;
}
