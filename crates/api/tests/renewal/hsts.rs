//! `Strict-Transport-Security` through the API router of this crate, for `renewal.rs`: sent only when the request came
//! over a secure connection (this server's own TLS, or a trusted proxy that says the client used HTTPS), never over
//! plain HTTP and never on a client's word.
//!
//! The closest tests are in `crates/server/tests/hsts.rs`, which send the same requests through the whole app. They
//! cannot be extended for this: the merge gate's mutation run (#521) runs only the tests of the crate it changes, so the
//! HSTS layer of `headla-api` needs a test in `headla-api`. These reuse `send` of `renewal.rs`, with an edge of their own.

use super::{send, PEER};
use headla_api::{AppState, Edge};
use headla_core::{ApiLimits, TrustedProxies};
use headla_testkit::{with_env, Env};
use serde_json::Value;
use std::sync::Arc;

/// One year for every subdomain (OWASP), written out here rather than read from the code under test.
const HSTS: &str = "max-age=31536000; includeSubDomains";
/// A peer inside the trusted proxy range `10.0.0.0/8`.
const PROXY: &str = "10.1.2.3:4000";
const HTTPS: [(&str, &str); 1] = [("x-forwarded-proto", "https")];

/// The router of this crate over `env`, trusting the proxies in `proxies`, ending TLS itself when `tls`.
fn app(env: &Env, proxies: &str, tls: bool) -> axum::Router {
    let services = Arc::new(env.offline_services());
    let list = TrustedProxies::parse(proxies).unwrap();
    let edge = Edge::new(&services, list, ApiLimits::default()).with_tls(tls);
    headla_api::router(AppState { services, edge }, axum::Router::new())
}

/// Every `Strict-Transport-Security` value of the answer to `GET /server/health` from `peer` with `headers`.
async fn hsts(app: &axum::Router, peer: &str, headers: &[(&'static str, &str)]) -> Vec<String> {
    let a = send(app, peer, ("GET", "/server/health"), Value::Null, headers).await;
    let values = a.all("strict-transport-security");
    values.into_iter().map(str::to_string).collect()
}

#[tokio::test]
async fn hsts_goes_out_over_tls_and_through_a_trusted_https_proxy() {
    with_env(false, |env| async move {
        assert_eq!(hsts(&app(&env, "", true), PEER, &[]).await, [HSTS]);
        let behind = app(&env, "10.0.0.0/8", false);
        assert_eq!(hsts(&behind, PROXY, &HTTPS).await, [HSTS]);
    })
    .await;
}

#[tokio::test]
async fn plain_http_and_an_untrusted_claim_get_no_hsts() {
    with_env(false, |env| async move {
        let plain = app(&env, "", false);
        assert!(hsts(&plain, PEER, &[]).await.is_empty());
        let claim = hsts(&plain, PEER, &HTTPS).await;
        assert!(claim.is_empty(), "no proxy is trusted");
        let behind = app(&env, "10.0.0.0/8", false);
        let http = hsts(&behind, PROXY, &[]).await;
        assert!(http.is_empty(), "the proxy says http");
        let client = hsts(&behind, PEER, &HTTPS).await;
        assert!(client.is_empty(), "a client cannot claim https");
    })
    .await;
}
