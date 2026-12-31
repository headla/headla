//! The edge of the server through the real router: the client address behind a trusted reverse
//! proxy (OWASP ASVS 5.0.0 V4.1.3; RFC 7239) and the general rate limit per caller (ASVS V2.4.1;
//! RFC 6585, section 4).

mod common;

use common::capture::capture;
use common::edge::{edge, via};
use common::{code, send_via, Answer, Services, Via};
use headla_api::Edge;
use headla_core::{ApiLimits, ProxyHeader};
use headla_services::ApiLimiter;
use headla_testkit::with_env;
use headla_testkit::{ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

async fn login(s: &Services, v: &Via, headers: &[(&str, &str)], pw: &str) -> Answer {
    let body = json!({"email": "editor@example.com", "password": pw});
    send_via(s, v, ("POST", "/auth/login"), (None, body), headers).await
}

/// The address the sessions list shows for the session of `access`.
async fn session_address(s: &Services, access: &str) -> String {
    let v = Via::default();
    let list = send_via(
        s,
        &v,
        ("GET", "/auth/sessions"),
        (Some(access), Value::Null),
        &[],
    )
    .await;
    list.body["data"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|i| i["current"] == true)
        .and_then(|i| i["ip_address"].as_str())
        .unwrap_or("")
        .to_string()
}

#[tokio::test]
async fn a_spoofed_forwarded_header_from_an_untrusted_peer_is_ignored_and_a_trusted_proxys_is_used()
{
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let e = edge(&s, "10.0.0.0/8", (1000, 1000), 6_000);
        // An address that is not a listed proxy cannot name another one.
        let spoof = [("x-forwarded-for", "1.2.3.4"), ("forwarded", "for=1.2.3.4")];
        let a = login(&s, &via(&e, "203.0.113.9:5000"), &spoof, EDITOR_PW).await;
        let access = a.body["data"]["access_token"]
            .as_str()
            .unwrap_or("")
            .to_string();
        assert_eq!(session_address(&s, &access).await, "203.0.113.9");
        // The listed proxy tells the real client (the client added "6.6.6.6" itself).
        let behind = [("x-forwarded-for", "6.6.6.6, 198.51.100.7")];
        let b = login(&s, &via(&e, "10.0.0.5:5000"), &behind, EDITOR_PW).await;
        let access = b.body["data"]["access_token"]
            .as_str()
            .unwrap_or("")
            .to_string();
        assert_eq!(session_address(&s, &access).await, "198.51.100.7");
        // It passes on what the client wrote into the other header: only the one the operator names is read, the log says once
        // that there is another one, and never what it says (issue #1858).
        let both = [
            ("x-forwarded-for", "198.51.100.7"),
            ("forwarded", "for=1.2.3.4"),
        ];
        let (sink, guard) = capture().await;
        let rfc = Edge {
            proxies: Arc::new((*e.proxies).clone().reading(ProxyHeader::Forwarded)),
            told: Arc::default(),
            ..e.clone()
        };
        for (edge, client, ignored) in [
            (&e, "198.51.100.7", "forwarded"),
            (&rfc, "1.2.3.4", "x-forwarded-for"),
        ] {
            let before = sink.text().len();
            let a = login(&s, &via(edge, "10.0.0.5:5000"), &both, EDITOR_PW).await;
            let access = a.body["data"]["access_token"].as_str().unwrap_or("");
            assert_eq!(session_address(&s, access).await, client);
            let again = login(&s, &via(edge, "10.0.0.5:5000"), &both, EDITOR_PW).await;
            assert_eq!(again.status, 200, "{}", again.body);
            let log = sink.text().split_off(before);
            let told: Vec<&str> = log
                .lines()
                .filter(|l| l.contains("proxy_header_ignored"))
                .collect();
            assert_eq!(told.len(), 1, "{log}");
            assert!(told[0].contains("WARN") && told[0].contains("HEADLA_PROXY_HEADER"));
            assert!(told[0].contains(&format!("header=\"{ignored}\"")), "{log}");
            assert!(!told[0].contains("1.2.3.4") && !told[0].contains("198.51"));
        }
        drop(guard);
        // With no proxy listed, the header is never read, even from a private address.
        let none = edge(&s, "", (1000, 1000), 6_000);
        let c = login(&s, &via(&none, "10.0.0.5:5000"), &behind, EDITOR_PW).await;
        let access = c.body["data"]["access_token"]
            .as_str()
            .unwrap_or("")
            .to_string();
        assert_eq!(session_address(&s, &access).await, "10.0.0.5");
    })
    .await;
}

#[tokio::test]
async fn people_behind_one_proxy_are_locked_out_one_address_at_a_time() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let e = edge(&s, "10.0.0.0/8", (1000, 1000), 6_000);
        // A `Forwarded` that this client writes, another one each time, does not hide its address (issue #1858).
        let forged: Vec<String> = (0..25).map(|i| format!("for=203.0.113.{i}")).collect();
        let a_side = |i: usize| {
            [
                ("x-forwarded-for", "198.51.100.1"),
                ("forwarded", forged[i].as_str()),
            ]
        };
        let b_side = [("x-forwarded-for", "198.51.100.2")];
        let proxy = via(&e, "10.0.0.5:5000");
        // One client fails with many emails until its address is locked.
        let mut locked = 0;
        for i in 0..25 {
            let body =
                json!({"email": format!("nobody{i}@example.com"), "password": "x wrong 1234"});
            let route = ("POST", "/auth/login");
            let a = send_via(&s, &proxy, route, (None, body), &a_side(i)).await;
            if a.status == 429 {
                locked = i;
                break;
            }
        }
        assert!(locked > 0, "the address was never locked");
        let again = login(&s, &proxy, &a_side(24), EDITOR_PW).await;
        assert_eq!(again.status, 429, "that client stays locked");
        // Another person behind the same proxy is not.
        let other = login(&s, &proxy, &b_side, EDITOR_PW).await;
        assert_eq!(other.status, 200, "{}", other.body);
    })
    .await;
}

/// Behind a proxy the reported address is counted, whatever `Forwarded` the client writes (issue #1858).
async fn a_forged_header_does_not_get_round_the_limit(s: &Services) {
    let e = edge(s, "10.0.0.0/8", (3, 2), 6_015);
    let (proxy, route) = (via(&e, "10.0.0.5:5000"), ("GET", "/items/articles"));
    let reads = [(7, 200), (7, 200), (7, 200), (7, 429), (8, 200)];
    for (n, (client, status)) in reads.into_iter().enumerate() {
        let (client, forged) = (format!("198.51.100.{client}"), format!("for=203.0.113.{n}"));
        let headers = [("x-forwarded-for", &*client), ("forwarded", &*forged)];
        let a = send_via(s, &proxy, route, (None, Value::Null), &headers).await;
        assert_eq!(a.status, status, "read {n}");
    }
}

#[tokio::test]
async fn a_caller_over_the_limit_gets_429_with_retry_after_and_others_are_not_affected() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let e = edge(&s, "", (3, 2), 6_015);
        let v = via(&e, "203.0.113.9:5000");
        let get = |token: Option<&'static str>| {
            let (s, v) = (s.clone(), via(&e, "203.0.113.9:5000"));
            async move {
                send_via(
                    &s,
                    &v,
                    ("GET", "/items/articles"),
                    (token, Value::Null),
                    &[],
                )
                .await
            }
        };
        let editor = login(&s, &v, &[], EDITOR_PW).await;
        let editor_token: &'static str = Box::leak(
            editor.body["data"]["access_token"]
                .as_str()
                .unwrap_or("")
                .to_string()
                .into_boxed_str(),
        );
        // The sign-in above was a write of this address. Three reads as the editor are fine.
        for n in 0..3 {
            assert_eq!(get(Some(editor_token)).await.status, 200, "read {n}");
        }
        let refused = get(Some(editor_token)).await;
        assert_eq!(
            (refused.status, code(&refused)),
            (429, json!("TOO_MANY_ATTEMPTS"))
        );
        assert_eq!(
            refused.retry_after.as_deref(),
            Some("45"),
            "what is left of the minute"
        );
        assert_eq!(refused.first("content-type"), "application/problem+json");
        assert_eq!(refused.first("cache-control"), "no-store");
        assert_eq!(refused.body["instance"], "/items/articles");
        // Another person from the same address has their own count, and so has an anonymous one.
        let admin = common::access_token(&s, "admin@example.com", ADMIN_PW).await;
        let admin: &'static str = Box::leak(admin.into_boxed_str());
        assert_eq!(get(Some(admin)).await.status, 200);
        assert_eq!(get(None).await.status, 200);
        a_forged_header_does_not_get_round_the_limit(&s).await;
        // The liveness ping is never limited.
        for _ in 0..10 {
            let p = send_via(&s, &v, ("GET", "/server/ping"), (None, Value::Null), &[]).await;
            assert_eq!(p.status, 200);
        }
    })
    .await;
}

#[tokio::test]
async fn writes_have_their_own_lower_limit_and_the_next_minute_starts_again() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let clock = Arc::new(AtomicU64::new(6_000));
        let limits = ApiLimits {
            reads_per_minute: 100,
            writes_per_minute: 2,
            ..ApiLimits::default()
        };
        let ticking = clock.clone();
        let e = Edge {
            limiter: Arc::new(ApiLimiter::with_clock(
                s.ctx.cache.clone(),
                limits,
                Arc::new(move || ticking.load(Ordering::SeqCst)),
            )),
            ..Edge::standard(&s)
        };
        let v = via(&e, "203.0.113.9:5000");
        let token = login(&s, &v, &[], EDITOR_PW).await.body["data"]["access_token"]
            .as_str()
            .unwrap_or("")
            .to_string();
        let post = |n: u32| {
            let (s, v, t) = (s.clone(), via(&e, "203.0.113.9:5000"), token.clone());
            async move {
                let body = json!({"title": format!("T{n}"), "slug": format!("t-{n}")});
                send_via(&s, &v, ("POST", "/items/articles"), (Some(&t), body), &[]).await
            }
        };
        // The sign-in was a write of this address; the editor's own writes are counted apart.
        assert_eq!(post(1).await.status, 200);
        assert_eq!(post(2).await.status, 200);
        let third = post(3).await;
        assert_eq!(
            (third.status, code(&third)),
            (429, json!("TOO_MANY_ATTEMPTS"))
        );
        assert_eq!(third.retry_after.as_deref(), Some("60"));
        // Reads of the same person are not used up by their writes.
        let read = send_via(
            &s,
            &v,
            ("GET", "/items/articles"),
            (Some(&token), Value::Null),
            &[],
        )
        .await;
        assert_eq!(read.status, 200);
        clock.store(6_060, Ordering::SeqCst);
        assert_eq!(post(4).await.status, 200, "a new minute");
    })
    .await;
}

#[tokio::test]
async fn the_limits_can_be_turned_off_with_zero() {
    with_env(true, |env| async move {
        let s = Arc::new(env.offline_services());
        let e = edge(&s, "", (0, 0), 6_000);
        let v = via(&e, "203.0.113.9:5000");
        for _ in 0..30 {
            let a = send_via(&s, &v, ("GET", "/items/articles"), (None, Value::Null), &[]).await;
            assert_eq!(a.status, 200);
        }
    })
    .await;
}
