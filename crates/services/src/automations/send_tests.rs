//! Sending through the webhook action with fake repositories: a test delivery is signed with the key and kept; a receiver that fails or
//! cannot be reached is a failed delivery with a reason.

use super::tests::{admin, field_of, given, snap};
use crate::testing::{calling, services, Fakes};
use crate::Services;
use headla_core::automations::*;
use headla_net::sign::signature;
use headla_testkit::receiver::Receiver;

async fn hook_for(s: &Services, url: &str) -> (Webhook, String) {
    let mut g = given(url);
    g.collections = Some(vec![]);
    let m = s.webhooks.create(&g, &admin()).await.expect("made");
    (m.webhook, m.secret)
}

fn only_attempt(f: &Fakes) -> Delivery {
    f.webhooks
        .attempts
        .lock()
        .map(|a| a[0].clone())
        .expect("an attempt was kept")
}

#[tokio::test]
async fn a_test_delivery_is_signed_with_the_key_and_kept_in_the_deliveries() {
    let (s, f) = services(snap());
    let receiver = Receiver::start(&[], 204).await;
    let (hook, secret) = hook_for(&s, &receiver.url).await;
    let sent = s
        .webhooks
        .send_test(&hook.id, &admin())
        .await
        .expect("sent");
    assert_eq!(
        (sent.status.as_str(), sent.http_status, sent.event.as_str()),
        ("ok", Some(204), "webhook.test")
    );
    let got = receiver.seen();
    assert_eq!(got.len(), 1);
    let (timestamp, sig) = (
        got[0].header("x-headla-timestamp"),
        got[0].header("x-headla-signature"),
    );
    assert_eq!(
        sig,
        signature(&secret, timestamp.parse().unwrap_or(0), &got[0].body)
    );
    assert_eq!(got[0].header("x-headla-delivery"), sent.delivery);
    let body = delivery_value(&got[0].body);
    assert_eq!(
        (body["event"].as_str(), body["delivery"].as_str()),
        (Some("webhook.test"), Some(sent.delivery.as_str()))
    );
    assert_eq!(only_attempt(&f).id, sent.id);
    let listed = s
        .webhooks
        .deliveries(&hook.id, &admin())
        .await
        .unwrap_or_default();
    assert_eq!(listed.len(), 1);
}

#[tokio::test]
async fn a_receiver_that_fails_or_cannot_be_reached_is_a_failed_delivery_with_a_reason_and_no_body()
{
    let (s, _f) = services(snap());
    let receiver = Receiver::start(&[], 500).await;
    let (hook, _) = hook_for(&s, &receiver.url).await;
    let sent = s
        .webhooks
        .send_test(&hook.id, &admin())
        .await
        .expect("recorded");
    assert_eq!(
        (sent.status.as_str(), sent.http_status),
        ("failed", Some(500))
    );
    assert_eq!(
        sent.error.as_deref(),
        Some("the receiver answered 500 Internal Server Error")
    );
    let down = {
        let r = Receiver::start(&[], 200).await;
        r.url.clone()
    };
    let (gone, _) = hook_for(&s, &down).await;
    let unreachable = s
        .webhooks
        .send_test(&gone.id, &admin())
        .await
        .expect("recorded");
    assert_eq!(
        (unreachable.status.as_str(), unreachable.http_status),
        ("failed", None)
    );
    assert!(unreachable.error.is_some_and(|e| !e.is_empty()));
}

/// The operator makes the list of hosts shorter and starts again: the webhook that is there hears nothing more, and nobody saves its
/// address again. Closest test: the one above, whose receiver may be called.
#[tokio::test]
async fn a_host_that_is_not_listed_is_refused_when_it_is_saved_and_when_it_is_called() {
    let (open, f) = services(snap());
    let receiver = Receiver::start(&[], 204).await;
    let (hook, _) = hook_for(&open, &receiver.url).await;
    let s = calling(&f, "*.example.com");
    let sent = s.webhooks.send_test(&hook.id, &admin()).await;
    let sent = sent.expect("recorded");
    assert_eq!((sent.status.as_str(), sent.http_status), ("failed", None));
    let why = sent.error.unwrap_or_default();
    assert!(
        why.contains("operator") && why.contains("127.0.0.1"),
        "{why}"
    );
    assert!(receiver.seen().is_empty());

    let refused = s.webhooks.create(&given(&receiver.url), &admin()).await;
    assert_eq!(
        field_of(refused.map(|_| ()).expect_err("not listed")),
        "url"
    );
    let change = async |patch: WebhookPatch| {
        let saved = s.webhooks.update(&hook.id, &patch, &admin()).await;
        saved.map(|w| w.enabled).map_err(field_of)
    };
    let with = |url: Option<&str>, enabled: Option<bool>| WebhookPatch {
        url: url.map(String::from),
        enabled,
        ..Default::default()
    };
    let no = || Err("url".to_string());
    assert_eq!(change(with(None, Some(true))).await, no());
    // The form sends the address with the switch; it can still be switched off, but not to another host that is not listed.
    assert_eq!(
        change(with(Some(&receiver.url), Some(false))).await,
        Ok(false)
    );
    assert_eq!(change(with(Some("https://evil.test/x"), None)).await, no());
    let below = "https://hooks.example.com/x";
    assert_eq!(change(with(Some(below), Some(true))).await, Ok(true));
}
