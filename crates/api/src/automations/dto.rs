//! Webhook DTOs: a webhook as the API shows it (never with its sealed key; the key only when it is given, once) and what makes one.

use headla_core::automations::{Delivery, Webhook, WebhookPatch};
use headla_wire::automations as wire;
use serde_json::Value;

pub use headla_wire::automations::WebhookBody;

/// The webhook as listed. `secret` is given only when the webhook is made or its key renewed.
pub fn webhook_wire(w: &Webhook, secret: Option<&str>) -> wire::Webhook {
    wire::Webhook {
        id: w.id.clone(),
        name: w.name.clone(),
        url: w.url.clone(),
        collections: w.collections.clone(),
        events: w.events.clone(),
        enabled: w.enabled,
        created: w.created.clone(),
        updated: w.updated.clone(),
        secret: secret.map(String::from),
    }
}

pub fn webhook_json(w: &Webhook, secret: Option<&str>) -> Value {
    serde_json::to_value(webhook_wire(w, secret)).unwrap_or(Value::Null)
}

pub fn delivery_json(d: &Delivery) -> Value {
    serde_json::to_value(wire::Delivery {
        id: d.id.clone(),
        webhook: d.webhook.clone(),
        delivery: d.delivery.clone(),
        event: d.event.clone(),
        collection: d.collection.clone(),
        item: d.item.clone(),
        attempt: d.attempt,
        status: d.status.clone(),
        http_status: d.http_status,
        error: d.error.clone(),
        at: d.at.clone(),
        duration_ms: d.duration_ms,
    })
    .unwrap_or(Value::Null)
}

/// What the body asks for, as the service takes it.
pub fn patch_of(b: WebhookBody) -> WebhookPatch {
    WebhookPatch {
        name: b.name,
        url: b.url,
        collections: b.collections,
        events: b.events,
        enabled: b.enabled,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hook() -> Webhook {
        Webhook {
            id: "w1".into(),
            name: "Site".into(),
            url: "https://example.com/h".into(),
            collections: vec![],
            events: vec!["created".into()],
            enabled: true,
            created: "2026-11-29T10:00:00Z".into(),
            updated: "2026-11-29T10:00:00Z".into(),
        }
    }

    #[test]
    fn the_key_is_only_there_when_given() {
        assert!(webhook_json(&hook(), None).get("secret").is_none());
        assert_eq!(webhook_json(&hook(), Some("whsec_x"))["secret"], "whsec_x");
        assert!(!webhook_json(&hook(), None).to_string().contains("secret"));
    }

    #[test]
    fn a_body_becomes_a_patch_field_by_field() {
        let b = WebhookBody {
            name: Some("n".into()),
            enabled: Some(false),
            ..Default::default()
        };
        let p = patch_of(b);
        assert_eq!(
            (p.name.as_deref(), p.enabled, p.url),
            (Some("n"), Some(false), None)
        );
    }
}
