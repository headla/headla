//! `/webhooks` over HTTP (issue #242): only an administrator manages webhooks; a webhook is made with a key that is shown once; a
//! bad address, no event or an unknown collection is refused at its field; a change, a new key, a test delivery, the list of deliveries
//! and a delete.

mod common;

use common::{access_token, send, Answer, Services};
use headla_testkit::receiver::Receiver;
use headla_testkit::{with_env, ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};
use std::sync::Arc;

fn hook(url: &str) -> Value {
    json!({"name": "Rebuild the site", "url": url, "collections": ["articles"], "events": ["created", "updated"]})
}

async fn made(s: &Services, admin: &str, url: &str) -> (String, String) {
    let a = send(s, "POST", "/webhooks", Some(admin), hook(url)).await;
    assert_eq!(a.status, 201, "{:?}", a.body);
    let (id, secret) = (
        a.body["data"]["id"].as_str(),
        a.body["data"]["secret"].as_str(),
    );
    (
        id.unwrap_or("").to_string(),
        secret.unwrap_or("").to_string(),
    )
}

#[tokio::test]
async fn only_an_administrator_manages_webhooks_and_the_key_is_shown_once() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let (admin, editor) = (
            access_token(&s, "admin@example.com", ADMIN_PW).await,
            access_token(&s, "editor@example.com", EDITOR_PW).await,
        );
        let (id, secret) = made(&s, &admin, "https://hooks.example.com/build").await;
        assert!(secret.starts_with("whsec_"), "{secret}");
        for (method, path) in [
            ("GET", "/webhooks".to_string()),
            ("POST", "/webhooks".into()),
            ("GET", format!("/webhooks/{id}")),
            ("DELETE", format!("/webhooks/{id}")),
            ("POST", format!("/webhooks/{id}/test")),
            ("POST", format!("/webhooks/{id}/secret")),
        ] {
            let a = send(
                &s,
                method,
                &path,
                Some(&editor),
                hook("https://hooks.example.com/x"),
            )
            .await;
            assert_eq!(a.status, 403, "{method} {path} by an editor: {:?}", a.body);
            let a = send(&s, method, &path, None, hook("https://hooks.example.com/x")).await;
            assert_eq!(a.status, 403, "{method} {path} without a token");
        }
        let listed = send(&s, "GET", "/webhooks", Some(&admin), json!(null)).await;
        assert_eq!(listed.body["data"].as_array().map(Vec::len), Some(1));
        let text = listed.body.to_string();
        assert!(
            !text.contains(&secret) && !text.contains("secret"),
            "the list never has the key: {text}"
        );
        let one = send(
            &s,
            "GET",
            &format!("/webhooks/{id}"),
            Some(&admin),
            json!(null),
        )
        .await;
        assert!(!one.body.to_string().contains("secret"));
        let renewed = send(
            &s,
            "POST",
            &format!("/webhooks/{id}/secret"),
            Some(&admin),
            json!(null),
        )
        .await;
        let fresh = renewed.body["data"]["secret"].as_str().unwrap_or("");
        assert!(
            fresh.starts_with("whsec_") && fresh != secret,
            "{:?}",
            renewed.body
        );
    })
    .await;
}

#[tokio::test]
async fn a_bad_address_no_event_or_an_unknown_collection_is_refused_at_its_field() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let field_of = |a: &common::Answer| {
            a.body["errors"][0]["field"]
                .as_str()
                .unwrap_or("")
                .to_string()
        };
        let plain = send(
            &s,
            "POST",
            "/webhooks",
            Some(&admin),
            hook("http://hooks.example.com/x"),
        )
        .await;
        assert_eq!(
            (plain.status, field_of(&plain).as_str()),
            (400, "url"),
            "{:?}",
            plain.body
        );
        let mut body = hook("https://hooks.example.com/x");
        body["events"] = json!([]);
        let none = send(&s, "POST", "/webhooks", Some(&admin), body).await;
        assert_eq!((none.status, field_of(&none).as_str()), (400, "events"));
        let mut body = hook("https://hooks.example.com/x");
        body["collections"] = json!(["nothing"]);
        let unknown = send(&s, "POST", "/webhooks", Some(&admin), body).await;
        assert_eq!(
            (unknown.status, field_of(&unknown).as_str()),
            (400, "collections")
        );
        let metadata = send(
            &s,
            "POST",
            "/webhooks",
            Some(&admin),
            hook("https://169.254.169.254/latest"),
        )
        .await;
        assert_eq!(
            (metadata.status, field_of(&metadata).as_str()),
            (400, "url")
        );
        let nothing = send(&s, "POST", "/webhooks", Some(&admin), json!({})).await;
        assert_eq!((nothing.status, field_of(&nothing).as_str()), (400, "name"));
        let listed = send(&s, "GET", "/webhooks", Some(&admin), json!(null)).await;
        assert_eq!(
            listed.body["data"].as_array().map(Vec::len),
            Some(0),
            "nothing was made"
        );
    })
    .await;
}

/// One request of the administrator.
async fn admin_call(s: &Services, admin: &str, method: &str, path: &str, body: Value) -> Answer {
    send(s, method, path, Some(admin), body).await
}

/// The change: switched off, one event, the rest as it was.
async fn changed(s: &Services, admin: &str, id: &str) {
    let path = format!("/webhooks/{id}");
    let off = admin_call(
        s,
        admin,
        "PATCH",
        &path,
        json!({"enabled": false, "events": ["deleted"]}),
    )
    .await;
    let data = &off.body["data"];
    assert_eq!(
        (off.status, &data["enabled"], &data["name"]),
        (200, &json!(false), &json!("Rebuild the site")),
        "{:?}",
        off.body
    );
    assert_eq!(data["events"], json!(["deleted"]));
}

/// The test delivery reaches the receiver and is listed.
async fn tested(s: &Services, admin: &str, id: &str, receiver: &Receiver) {
    let test = admin_call(
        s,
        admin,
        "POST",
        &format!("/webhooks/{id}/test"),
        json!(null),
    )
    .await;
    let data = &test.body["data"];
    assert_eq!(
        (test.status, &data["status"], &data["event"]),
        (200, &json!("ok"), &json!("webhook.test")),
        "{:?}",
        test.body
    );
    assert_eq!(receiver.seen().len(), 1);
    let kept = admin_call(
        s,
        admin,
        "GET",
        &format!("/webhooks/{id}/deliveries"),
        json!(null),
    )
    .await;
    assert_eq!(kept.body["data"].as_array().map(Vec::len), Some(1));
    assert_eq!(kept.body["data"][0]["http_status"], 200);
}

/// The delete takes the webhook and its deliveries; the activity list names the changes and never the key.
async fn deleted(s: &Services, admin: &str, id: &str) {
    let gone = admin_call(s, admin, "DELETE", &format!("/webhooks/{id}"), json!(null)).await;
    assert_eq!(gone.status, 204);
    for path in [
        format!("/webhooks/{id}"),
        format!("/webhooks/{id}/deliveries"),
    ] {
        assert_eq!(
            admin_call(s, admin, "GET", &path, json!(null)).await.status,
            404,
            "{path}"
        );
    }
    let log = "/activity?filter[collection][_eq]=webhooks&limit=10";
    let text = admin_call(s, admin, "GET", log, json!(null))
        .await
        .body
        .to_string();
    assert!(
        text.contains("create") && text.contains("delete") && !text.contains("whsec_"),
        "{text}"
    );
}

#[tokio::test]
async fn a_webhook_is_changed_tested_listed_with_its_deliveries_and_deleted() {
    with_env(true, |env| async move {
        let s: Services = Arc::new(env.offline_services());
        let admin = access_token(&s, "admin@example.com", ADMIN_PW).await;
        let receiver = Receiver::start(&[], 200).await;
        let (id, _) = made(&s, &admin, &receiver.url).await;
        changed(&s, &admin, &id).await;
        tested(&s, &admin, &id, &receiver).await;
        deleted(&s, &admin, &id).await;
    })
    .await;
}
