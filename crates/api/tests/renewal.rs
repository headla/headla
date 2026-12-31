//! `/auth/refresh` and `/auth/logout` through the API router of this crate (issue #627): the exact status of each, the
//! headers that sign a browser out, the refusal of a locked address, and how the rate-limit layer counts these paths.
//!
//! The closest tests are in `crates/server/tests/edge_renewal.rs`, which send the same requests through the whole app with
//! the same edge. They cannot be extended for this: the merge gate's mutation run (#521) runs only the tests of the crate
//! it changes, so the handlers and the rate-limit layer of `headla-api` need a test in `headla-api` that reaches them.
//! `common::app` is not used: it builds the standard edge, and these tests need limits and a clock of their own; `common::read`
//! is, so each success answer is checked against the OpenAPI document (#829).

use axum::extract::ConnectInfo;
use axum::http::HeaderValue;
use headla_api::{AppState, Edge};
use headla_core::{ApiLimits, TrustedProxies, PER_IP};
use headla_services::ApiLimiter;
use headla_testkit::http::request;
use headla_testkit::{with_env, Env, ADMIN_PW};
use serde_json::{json, Value};
use std::net::SocketAddr;
use std::sync::Arc;

#[path = "renewal/address.rs"]
mod address;
mod common;
use common::Answer;
#[path = "renewal/hsts.rs"]
mod hsts;
#[path = "renewal/limit.rs"]
mod limit;
#[path = "renewal/locked.rs"]
mod locked;
#[path = "renewal/provider.rs"]
mod provider;

const PEER: &str = "203.0.113.9:5000";
const OTHER: &str = "198.51.100.7:5000";
/// What `/auth/logout` sends to remove the refresh cookie of a project served over plain HTTP.
const CLEARED: &str = "headla_refresh=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0";

/// The router of this crate over `env`, with `reads` and `writes` a minute (0 = no limit) on a clock that stands still.
fn app(env: &Env, (reads, writes): (u32, u32)) -> axum::Router {
    let services = Arc::new(env.offline_services());
    let limits = ApiLimits {
        reads_per_minute: reads,
        writes_per_minute: writes,
        ..ApiLimits::default()
    };
    let clock = Arc::new(|| 6_000);
    let limiter = ApiLimiter::with_clock(services.ctx.cache.clone(), limits, clock);
    let edge = Edge {
        proxies: Arc::new(TrustedProxies::default()),
        told: Arc::default(),
        limiter: Arc::new(limiter),
        tls: false,
        max_limit: headla_core::MaxLimit::default(),
        origins: Arc::default(),
        read_limits: Default::default(),
        holds: Default::default(),
    };
    headla_api::router(AppState { services, edge }, axum::Router::new())
}

/// `method uri` with the JSON `body` and the extra `headers`, from the peer address `peer`.
async fn send(
    app: &axum::Router,
    peer: &str,
    (method, uri): (&str, &str),
    body: Value,
    headers: &[(&'static str, &str)],
) -> Answer {
    let text = if body.is_null() {
        String::new()
    } else {
        body.to_string()
    };
    let mut req = request(method, uri, None, &text);
    for (name, value) in headers {
        req.headers_mut()
            .insert(*name, HeaderValue::from_str(value).unwrap());
    }
    req.extensions_mut()
        .insert(ConnectInfo(peer.parse::<SocketAddr>().unwrap()));
    common::exchange(app, req).await
}

/// A refresh token of the demo administrator, from a sign-in at `peer`.
async fn refresh_token(app: &axum::Router, peer: &str) -> String {
    let login = json!({"email": "admin@example.com", "password": ADMIN_PW});
    let a = send(app, peer, ("POST", "/auth/login"), login, &[]).await;
    assert_eq!(a.status, 200, "{}", a.body);
    a.body["data"]["refresh_token"]
        .as_str()
        .unwrap()
        .to_string()
}

/// `token` in the body of `uri`, from `peer`, with the extra `headers`.
async fn with_token(
    app: &axum::Router,
    peer: &str,
    uri: &str,
    token: &str,
    headers: &[(&'static str, &str)],
) -> Answer {
    send(
        app,
        peer,
        ("POST", uri),
        json!({ "refresh_token": token }),
        headers,
    )
    .await
}

/// `POST uri` from a browser at `peer`: the refresh `cookie` of `token` and, with `csrf`, the CSRF header; no token in the body.
async fn from_browser(
    app: &axum::Router,
    peer: &str,
    uri: &str,
    token: &str,
    csrf: bool,
) -> Answer {
    let cookie = format!("headla_refresh={token}");
    let mut jar = vec![("cookie", cookie.as_str())];
    if csrf {
        jar.push(("x-headla-csrf", "1"));
    }
    send(app, peer, ("POST", uri), json!({}), &jar).await
}

/// The status of a renewal of `token` (in the body) from `peer`.
async fn renewal_status(app: &axum::Router, peer: &str, token: &str) -> u16 {
    with_token(app, peer, "/auth/refresh", token, &[])
        .await
        .status
}

/// The headers of `a` that sign a browser out: its `set-cookie` and `clear-site-data` values.
fn sign_out_headers(a: &Answer) -> (Vec<&str>, Vec<&str>) {
    (a.all("set-cookie"), a.all("clear-site-data"))
}

/// Lock `peer` for renewals: as many refresh tokens it does not know as the address may try (the last one locks, issue #749).
async fn lock(app: &axum::Router, peer: &str) {
    for i in 0..PER_IP.free {
        let guess = with_token(app, peer, "/auth/refresh", &format!("a guess {i}"), &[]).await;
        assert_eq!(guess.status, 401, "guess {i}: {}", guess.body);
    }
}

#[tokio::test]
async fn refresh_answers_a_body_token_in_the_answer_and_a_browser_in_its_cookie() {
    with_env(true, |env| async move {
        let app = app(&env, (0, 0));
        assert_eq!(renewal_status(&app, PEER, "made up").await, 401);
        // A token in the body needs no CSRF header and gets its tokens in the answer, no cookie.
        let r = refresh_token(&app, PEER).await;
        let renewed = with_token(&app, PEER, "/auth/refresh", &r, &[]).await;
        assert_eq!(renewed.status, 200, "{}", renewed.body);
        let data = &renewed.body["data"];
        assert!(
            data["access_token"].as_str().is_some_and(|t| !t.is_empty()),
            "{data}"
        );
        let next = data["refresh_token"].as_str().unwrap_or("").to_string();
        assert!(!next.is_empty() && next != r, "a new refresh token: {data}");
        assert!(
            renewed.all("set-cookie").is_empty(),
            "no cookie for a body token"
        );
        // The cookie of a browser: the new refresh token replaces the cookie.
        let browser = from_browser(&app, PEER, "/auth/refresh", &next, true).await;
        assert_eq!(browser.status, 200, "{}", browser.body);
        let set = browser.all("set-cookie");
        let replaced = |c: &&str| c.starts_with("headla_refresh=") && !c.contains("Max-Age=0");
        assert!(set.iter().any(replaced), "{set:?}");
        // No token at all, or a cookie without the CSRF header: nothing is looked up, and the answer says why (#831).
        let none = send(&app, PEER, ("POST", "/auth/refresh"), json!({}), &[]).await;
        assert_eq!(none.status, 401, "no cookie: {}", none.body);
        let forged = from_browser(&app, PEER, "/auth/refresh", &next, false).await;
        assert_eq!(forged.status, 403, "no CSRF header: {}", forged.body);
        assert_eq!(
            sign_out_headers(&forged),
            (vec![], vec![]),
            "the cookie stays"
        );
    })
    .await;
}

#[tokio::test]
async fn logout_ends_the_session_and_clears_only_a_browser() {
    with_env(true, |env| async move {
        let app = app(&env, (0, 0));
        // A body token: 204, the session ends, and nothing is said to a browser.
        let r = refresh_token(&app, PEER).await;
        let out = with_token(&app, PEER, "/auth/logout", &r, &[]).await;
        assert_eq!(out.status, 204, "{}", out.body);
        assert_eq!(sign_out_headers(&out), (vec![], vec![]));
        assert_eq!(renewal_status(&app, PEER, &r).await, 401, "ended");
        // The cookie: 204, no cookie, an empty browser store, and nothing kept by a cache.
        let r = refresh_token(&app, PEER).await;
        let out = from_browser(&app, PEER, "/auth/logout", &r, true).await;
        assert_eq!(out.status, 204, "{}", out.body);
        assert_eq!(sign_out_headers(&out), (vec![CLEARED], vec!["\"storage\""]));
        assert!(
            out.all("cache-control").contains(&"no-store"),
            "{:?}",
            out.headers
        );
        assert_eq!(renewal_status(&app, PEER, &r).await, 401, "ended");
    })
    .await;
}
