//! How much one request may ask for in its address (issue #1861; OWASP ASVS 5.0.0 V15.2.2): the conditions of a filter, however it is
//! written, and the length of the address.
//!
//! The closest tests are those of `crates/core/src/items/query_size_tests.rs`, which count without a server, and `max_limit.rs` here, about
//! the items of an answer. Neither sends an address that is too long, which no reader of a query ever sees.

mod common;

use axum::routing::get;
use axum::Router;
use common::{app_with, as_admin, exchange, send};
use headla_testkit::http::{query_value, request};
use headla_testkit::with_env;
use serde_json::{json, Value};

/// A filter of `n` conditions in nested groups.
fn filter(n: usize) -> String {
    let one = json!({"title": {"_contains": "a"}});
    let half = vec![one.clone(); n / 2];
    let rest = vec![one; n - n / 2];
    let nested = json!({"_or": [{"_and": half}, {"_or": [{"_or": rest}]}]});
    query_value(&nested.to_string())
}

/// The path of the articles, with a parameter no route knows that makes the address `length` bytes long.
fn long(path: &str, length: usize) -> String {
    let start = format!("{path}?x=");
    format!("{start}{}", "a".repeat(length - start.len()))
}

#[tokio::test]
async fn a_filter_of_201_conditions_is_refused_and_one_of_200_answered() {
    with_env(true, |env| async move {
        let app = common::app(&env);
        let bracket = "filter[status][_eq]=published";
        for (query, want) in [
            (format!("filter={}", filter(200)), 200),
            (format!("filter={}&{bracket}", filter(199)), 200),
            (format!("filter={}", filter(201)), 400),
            (format!("filter={}&{bracket}", filter(200)), 400),
        ] {
            for route in ["/items/articles", "/export/articles"] {
                let path = format!("{route}?fields=title&{query}");
                if route.starts_with("/export") && want == 200 {
                    continue;
                }
                let (st, v) = send(&app, "GET", &path, None, "").await;
                assert_eq!(st, want, "{route}: {v}");
                if want == 400 {
                    assert_eq!(v["code"], "INVALID_QUERY_PARAMETER");
                    let said = v["detail"].as_str().unwrap_or_default();
                    assert!(said.contains("200 conditions"), "{said}");
                }
            }
        }
    })
    .await;
}

#[tokio::test]
async fn a_row_policy_holds_as_many_conditions_as_a_filter() {
    with_env(true, |env| async move {
        let (app, admin) = as_admin(&env).await;
        let one = json!({"title": {"_eq": "a"}});
        for (n, want) in [(200, 200), (201, 400)] {
            let body = json!({"role": "author", "collection": "articles", "privilege": "select",
                "name": format!("many {n}"), "using": {"_or": vec![&one; n]}});
            let (st, v) = send(&app, "POST", "/policies", Some(&admin), &body.to_string()).await;
            assert_eq!(if st < 300 { 200 } else { st }, want, "{v}");
            if want == 400 {
                assert_eq!(v["code"], "INVALID_BODY", "{v}");
                assert!(v["detail"]
                    .as_str()
                    .unwrap_or_default()
                    .contains("row policy"));
            }
        }
    })
    .await;
}

#[tokio::test]
async fn an_address_longer_than_32_kib_is_a_414_on_every_route() {
    with_env(true, |env| async move {
        let page = Router::new().route("/admin/articles", get(|| async { "{}" }));
        let app = app_with(&env, page);
        for path in ["/items/articles", "/server/ping", "/admin/articles"] {
            let fits = send(&app, "GET", &long(path, 32 * 1024), None, "").await;
            assert!(fits.0 < 300, "{path}: {fits:?}");
            let address = long(path, 32 * 1024 + 1);
            let refused = exchange(&app, request("GET", &address, None, "")).await;
            assert_eq!(refused.status, 414, "{path}");
            assert_eq!(refused.body["code"], "ADDRESS_TOO_LONG", "{path}");
        }
        let address = long("/items/articles", 40_000);
        let refused = exchange(&app, request("GET", &address, None, "")).await;
        assert_eq!(refused.body["instance"], Value::from("/items/articles"));
        assert!(!refused.all("x-content-type-options").is_empty());
    })
    .await;
}
