//! The websites that may read the API from a browser (`HEADLA_ALLOWED_ORIGINS`, issue #1500; OWASP ASVS 5.0.0 V3.4.2), through the
//! real start and the real router.
//!
//! A new file. The closest tests are `every_answer_carries_the_security_headers` in `http_hygiene.rs`, which holds the default (`*`)
//! but runs on the services alone, with no configuration to put a list in, and
//! `a_remote_redis_without_tls_stops_the_start_unless_named` in `transport.rs`, which stops a start for a plain connection.

mod common;

use common::{send_via, Answer, Via};
use headla::{start, Config, StartError, Started};
use headla_api::Edge;
use headla_core::AllowedOrigins;
use serde_json::Value;
use std::sync::Arc;

const SHOP: &str = "https://www.example.com";

fn config(origins: &str) -> Config {
    Config {
        allowed_origins: origins.into(),
        ..Config::for_check(std::process::id(), "origins", false).unwrap()
    }
}

/// The answer to a page of the website `origin`.
async fn ask(s: &Started, edge: &Edge, (method, path): (&str, &str), origin: &str) -> Answer {
    let via = Via {
        edge: Some(edge.clone()),
        peer: None,
    };
    let headers = [
        ("origin", origin),
        ("access-control-request-method", "GET"),
        ("access-control-request-headers", "authorization"),
    ];
    let to = (method, path);
    let a = send_via(&s.services, &via, to, (None, Value::Null), &headers).await;
    let credentials = a.header("access-control-allow-credentials");
    assert!(credentials.is_empty(), "{method} {path} for {origin}");
    a
}

/// The websites the answers name for a page of `origin`: a preflight, a success and a refusal, which all say the same.
async fn named(s: &Started, edge: &Edge, origin: &str) -> Vec<String> {
    let preflight = ask(s, edge, ("OPTIONS", "/items/articles"), origin).await;
    let success = ask(s, edge, ("GET", "/server/ping"), origin).await;
    let refusal = ask(s, edge, ("GET", "/items/articles"), origin).await;
    let statuses = [preflight.status, success.status, refusal.status];
    assert_eq!(statuses, [200, 200, 403], "{}", refusal.body);
    let of = |a: &Answer| a.header("access-control-allow-origin");
    assert_eq!(of(&preflight), of(&success), "{origin}");
    assert_eq!(of(&refusal), of(&success), "{origin}");
    let varies = |a: &Answer| a.header("vary").join(",").contains("origin");
    let depends = *edge.origins != AllowedOrigins::Every;
    for a in [&preflight, &success, &refusal] {
        assert_eq!(varies(a), depends, "{origin}: {:?}", a.headers);
    }
    of(&success)
}

/// The first set-up gives no website a permission, a listed one neither (issue #1862).
async fn setup_names_nobody(s: &Started, edge: &Edge, origin: &str) {
    for method in ["OPTIONS", "GET", "POST"] {
        let a = ask(s, edge, (method, "/setup"), origin).await;
        let given = a.headers.iter().map(|(name, _)| name.as_str());
        let given: Vec<_> = given.filter(|n| n.starts_with("access-control-")).collect();
        assert!(given.is_empty(), "{method} for {origin}: {given:?}");
    }
}

#[tokio::test]
async fn only_a_listed_website_may_read_the_answers_and_never_with_credentials() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let s = match start(&config("https://WWW.example.com, http://localhost:3000")).await {
        Ok(s) => s,
        Err(e) => panic!("{e}"),
    };
    for listed in [SHOP, "http://localhost:3000"] {
        assert_eq!(named(&s, &s.edge, listed).await, [listed]);
        setup_names_nobody(&s, &s.edge, listed).await;
    }
    for other in [
        "https://evil.example",
        "http://www.example.com",
        "https://www.example.com:8443",
        "https://www.example.com.evil.example",
        "null",
    ] {
        assert!(named(&s, &s.edge, other).await.is_empty(), "{other}");
    }
    let edge = |value: &str| Edge {
        origins: Arc::new(AllowedOrigins::parse(value).unwrap()),
        ..s.edge.clone()
    };
    let nobody = edge("none");
    assert!(named(&s, &nobody, SHOP).await.is_empty());
    let default = edge("");
    assert_eq!(named(&s, &default, SHOP).await, ["*"]);
    s.discard().await;
}

#[tokio::test]
async fn a_value_that_is_not_a_list_of_origins_stops_the_start_and_names_the_entry() {
    for bad in ["www.example.com", "https://www.example.com/shop"] {
        let why = match start(&config(&format!("{SHOP}, {bad}"))).await {
            Err(StartError::Edge(why)) => why,
            Err(other) => panic!("another refusal: {other}"),
            Ok(_) => panic!("{bad} started"),
        };
        assert!(
            why.contains("HEADLA_ALLOWED_ORIGINS") && why.contains(&format!("\"{bad}\"")),
            "{why}"
        );
    }
}
