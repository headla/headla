//! The optional breached-password check end to end (OWASP ASVS 5.0.0 V6.2.12; NIST SP 800-63B-4
//! section 3.1.1.2): the client of the range service talks plain HTTP to a local stand-in, sends
//! only a five-character prefix, fails open when the service is down, and the setting that turns
//! the check on is off by default.

mod common;

use axum::http::StatusCode;
use common::{code, send, Services};
use headla::pwned::PwnedRange;
use headla_core::net::hosts::OutboundHosts;
use headla_services::auth::breach::RangeSource;
use headla_testkit::range_service::RangeService;
use headla_testkit::with_env;
use headla_testkit::{ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

#[tokio::test]
async fn the_client_sends_a_five_character_prefix_with_padding_and_returns_the_body() {
    let listing = "0018A45C4D1DEF81644B54AB7F969B88D65:3\r\n";
    let service = RangeService::start(listing, StatusCode::OK).await.unwrap();
    let source = PwnedRange::new(&service.url, OutboundHosts::Every);
    let body = source.range("5BAA6").await;
    assert_eq!(body.as_deref(), Ok(listing));
    assert_eq!(
        service.asked(),
        vec![("5BAA6".to_string(), "true".to_string())]
    );
}

#[tokio::test]
async fn an_answer_that_is_not_ok_and_a_service_that_is_down_are_errors() {
    let service = RangeService::start("busy", StatusCode::SERVICE_UNAVAILABLE)
        .await
        .unwrap();
    let why = PwnedRange::new(&service.url, OutboundHosts::Every)
        .range("00000")
        .await
        .unwrap_err();
    assert!(why.contains("503"), "{why}");
    let down = PwnedRange::new("http://127.0.0.1:1", OutboundHosts::Every)
        .range("00000")
        .await;
    assert!(down.is_err());
}

async fn sign_in_as(s: &Services, email: &str, password: &str) -> String {
    common::access_token(s, email, password).await
}

#[tokio::test]
async fn through_the_router_a_breached_password_is_refused_only_when_the_setting_is_on() {
    with_env(true, |env| async move {
        // The listing holds the digest suffix of the password the editor tries to choose.
        let full = headla_services::auth::breach::digest("a passphrase of plain words");
        let listing = format!("{}:12\r\n", &full[5..]);
        let service = RangeService::start(&listing, StatusCode::OK).await.unwrap();
        let s = Arc::new(env.offline_services_with(
            headla_testkit::PUBLIC_URL,
            Arc::new(PwnedRange::new(&service.url, OutboundHosts::Every)),
        ));
        let editor = sign_in_as(&s, "editor@example.com", EDITOR_PW).await;
        let change = |new: &str| json!({"current_password": EDITOR_PW, "new_password": new});
        // Off by default: the password passes and nothing was asked.
        let admin = sign_in_as(&s, "admin@example.com", ADMIN_PW).await;
        let read = send(&s, "GET", "/settings", Some(&admin), Value::Null).await;
        assert_eq!(read.body["data"]["check_breached_passwords"], false);
        let ok = send(&s, "POST", "/auth/password/change", Some(&editor), change("a passphrase of plain words")).await;
        assert_eq!(ok.status, 200, "{}", ok.body);
        assert!(service.asked().is_empty(), "no call while it is off");
        // An administrator turns it on; the same password is refused with a message that names
        // the field, and only the prefix reached the service.
        let on = send(&s, "PATCH", "/settings", Some(&admin), json!({"check_breached_passwords": true})).await;
        assert_eq!(on.status, 200, "{}", on.body);
        let editor = sign_in_as(&s, "editor@example.com", "a passphrase of plain words").await;
        let again = json!({"current_password": "a passphrase of plain words", "new_password": "a passphrase of plain words"});
        let refused = send(&s, "POST", "/auth/password/change", Some(&editor), again).await;
        assert_eq!((refused.status, code(&refused)), (400, json!("VALIDATION_FAILED")));
        assert_eq!(refused.body["errors"][0]["field"], "password");
        assert!(refused.body["errors"][0]["message"].as_str().unwrap_or("").contains("data breach"));
        let asked = service.asked();
        assert_eq!(asked.len(), 1);
        assert_eq!(asked[0].0.len(), 5, "only the prefix");
    })
    .await;
}
