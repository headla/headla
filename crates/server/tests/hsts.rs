//! `Strict-Transport-Security` (RFC 6797) through the whole app: only over a secure connection
//! (this server's own TLS, or a trusted proxy that says the client used HTTPS), never over plain HTTP,
//! and not on the word of a client or of a proxy nobody trusts (RFC 6797 section 7.1).

mod common;

use common::{send_via, Via};
use headla_api::Edge;
use headla_core::{ProxyHeader, TrustedProxies};
use headla_testkit::with_env;
use serde_json::Value;

const HSTS: &str = "max-age=31536000; includeSubDomains";

fn edge(s: &common::Services, proxies: &str, tls: bool) -> Edge {
    let list = TrustedProxies::parse(proxies).unwrap_or_default();
    Edge::new(s, list, headla_core::ApiLimits::default()).with_tls(tls)
}

/// The `Strict-Transport-Security` of the answer to `GET path`.
async fn hsts_of(
    s: &common::Services,
    via: &Via,
    path: &str,
    headers: &[(&str, &str)],
) -> Vec<String> {
    let a = send_via(s, via, ("GET", path), (None, Value::Null), headers).await;
    a.header("strict-transport-security")
}

#[tokio::test]
async fn a_server_that_ends_tls_sends_hsts_on_the_api_the_admin_and_errors() {
    with_env(false, |env| async move {
        let s = std::sync::Arc::new(env.offline_services());
        let via = Via {
            edge: Some(edge(&s, "", true)),
            peer: Some("203.0.113.5:4000"),
        };
        for path in [
            "/server/health",
            "/admin/",
            "/no/such/route",
            "/items/nothing",
        ] {
            assert_eq!(hsts_of(&s, &via, path, &[]).await, [HSTS], "{path}");
        }
    })
    .await;
}

#[tokio::test]
async fn plain_http_never_gets_hsts_whatever_the_client_claims() {
    with_env(false, |env| async move {
        let s = std::sync::Arc::new(env.offline_services());
        let plain = Via {
            edge: Some(edge(&s, "", false)),
            peer: Some("203.0.113.5:4000"),
        };
        assert!(hsts_of(&s, &plain, "/server/health", &[]).await.is_empty());
        let claim = [("x-forwarded-proto", "https"), ("forwarded", "proto=https")];
        assert!(
            hsts_of(&s, &plain, "/server/health", &claim)
                .await
                .is_empty(),
            "no proxy is trusted"
        );
        // A proxy is trusted, but this peer is not it.
        let other = Via {
            edge: Some(edge(&s, "10.0.0.0/8", false)),
            peer: Some("203.0.113.5:4000"),
        };
        assert!(
            hsts_of(&s, &other, "/admin/", &claim).await.is_empty(),
            "a client cannot claim https"
        );
    })
    .await;
}

#[tokio::test]
async fn a_trusted_proxy_that_reports_https_makes_the_answer_secure_and_one_that_reports_http_does_not(
) {
    with_env(false, |env| async move {
        let s = std::sync::Arc::new(env.offline_services());
        let behind = Via {
            edge: Some(edge(&s, "10.0.0.0/8", false)),
            peer: Some("10.0.0.7:4000"),
        };
        for path in ["/server/health", "/admin/"] {
            let https = hsts_of(&s, &behind, path, &[("x-forwarded-proto", "https")]).await;
            assert_eq!(https, [HSTS], "{path}");
        }
        // `Forwarded` says it only when the operator names that header (issue #1858).
        let list = TrustedProxies::parse("10.0.0.0/8").unwrap_or_default();
        let list = list.reading(ProxyHeader::Forwarded);
        let rfc = Via {
            edge: Some(Edge::new(&s, list, headla_core::ApiLimits::default())),
            peer: behind.peer,
        };
        let claim = [("forwarded", "for=1.2.3.4;proto=https")];
        let ignored = hsts_of(&s, &behind, "/server/health", &claim).await;
        assert!(ignored.is_empty(), "a client wrote it");
        let forwarded = hsts_of(
            &s,
            &rfc,
            "/server/health",
            &[("forwarded", "for=1.2.3.4;proto=https")],
        )
        .await;
        assert_eq!(forwarded, [HSTS]);
        assert!(hsts_of(
            &s,
            &behind,
            "/server/health",
            &[("x-forwarded-proto", "http")]
        )
        .await
        .is_empty());
        assert!(
            hsts_of(&s, &behind, "/server/health", &[]).await.is_empty(),
            "no word from the proxy"
        );
    })
    .await;
}
