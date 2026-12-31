//! The shapes of `/webhooks`: a webhook, one attempt to deliver, and the body that makes or changes a webhook.

use serde::{Deserialize, Serialize};

/// One webhook, as `GET /webhooks` lists it. The `secret` (the key that signs every delivery) is only in the answer that makes the webhook
/// or renews its key, once, and never in a list.
#[derive(Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Webhook {
    pub id: String,
    pub name: String,
    /// Where the deliveries go: `https://`, or `http://` for this machine.
    pub url: String,
    /// The collections it listens to; none listed means every collection.
    pub collections: Vec<String>,
    /// `created`, `updated` and `deleted`: the ones it listens to.
    pub events: Vec<String>,
    pub enabled: bool,
    pub created: String,
    pub updated: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret: Option<String>,
}

impl std::fmt::Debug for Webhook {
    /// The key is left out: `{:?}` in a log line or a panic message must not write it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Webhook")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("url", &self.url)
            .field("enabled", &self.enabled)
            .field("secret", &self.secret.as_ref().map(|_| "[redacted]"))
            .finish_non_exhaustive()
    }
}

crate::json_read!(Webhook {
    id,
    name,
    url,
    collections: default,
    events: default,
    enabled,
    created,
    updated,
    secret: default
});

/// One attempt to deliver, as `GET /webhooks/{id}/deliveries` lists it (newest first) and `POST /webhooks/{id}/test` answers.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Delivery {
    pub id: String,
    pub webhook: String,
    /// The id the receiver also gets in the body; every attempt of one delivery has the same.
    pub delivery: String,
    /// `item.created`, `item.updated`, `item.deleted` or `webhook.test`.
    pub event: String,
    pub collection: Option<String>,
    pub item: Option<String>,
    /// Which attempt of the delivery this is, from 1.
    pub attempt: u32,
    /// `ok`, `retry` (failed, and tried again later) or `failed` (failed, no attempts left).
    pub status: String,
    /// The status the receiver answered with, when it answered.
    pub http_status: Option<u16>,
    /// Why the attempt failed (never the receiver's answer).
    pub error: Option<String>,
    pub at: String,
    pub duration_ms: u64,
}

crate::json_read!(Delivery {
    id,
    webhook,
    delivery,
    event,
    collection: default,
    item: default,
    attempt,
    status,
    http_status: default,
    error: default,
    at,
    duration_ms
});

/// `POST /webhooks` and `PATCH /webhooks/{id}`: what a person gives; a field that is left out stays as it is (a new webhook needs a name, an
/// address and at least one event).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct WebhookBody {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub collections: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub events: Option<Vec<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub enabled: Option<bool>,
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_webhook_is_read_and_written_as_the_api_sends_it_and_the_key_stays_out_of_debug() {
        let sent = json!({"id": "w1", "name": "Site", "url": "https://e.com/h", "collections": ["articles"], "events": ["created"], "enabled": true,
            "created": "2026-11-29T10:00:00Z", "updated": "2026-11-29T10:00:00Z", "secret": "whsec_abc"});
        let hook: Webhook = serde_json::from_value(sent.clone()).expect("a webhook");
        assert_eq!(serde_json::to_value(&hook).ok(), Some(sent));
        assert!(!format!("{hook:?}").contains("whsec_abc"));
        let listed: Webhook = serde_json::from_value(
            json!({"id": "w1", "name": "Site", "url": "https://e.com/h", "enabled": false,
            "created": "x", "updated": "x"}),
        )
        .expect("a listed webhook");
        assert_eq!((listed.secret.clone(), listed.events.len()), (None, 0));
        assert!(serde_json::to_value(&listed).is_ok_and(|v| v.get("secret").is_none()));
    }

    #[test]
    fn a_delivery_is_read_with_or_without_the_receivers_status() {
        let sent = json!({"id": "d1", "webhook": "w1", "delivery": "x", "event": "item.created", "collection": "articles", "item": "7", "attempt": 2,
            "status": "ok", "http_status": 204, "error": null, "at": "2026-11-29T10:00:00Z", "duration_ms": 12});
        let d: Delivery = serde_json::from_value(sent.clone()).expect("a delivery");
        assert_eq!(
            (d.attempt, d.http_status, d.item.as_deref()),
            (2, Some(204), Some("7"))
        );
        assert_eq!(serde_json::to_value(&d).ok(), Some(sent));
        let down: Delivery = serde_json::from_value(json!({"id": "d2", "webhook": "w1", "delivery": "y", "event": "webhook.test", "attempt": 1,
            "status": "failed", "error": "refused", "at": "x", "duration_ms": 0})).expect("a failed delivery");
        assert_eq!((down.http_status, down.collection), (None, None));
    }

    #[test]
    fn a_body_leaves_out_what_it_does_not_change() {
        let b = WebhookBody {
            enabled: Some(false),
            ..Default::default()
        };
        assert_eq!(
            serde_json::to_value(&b).ok(),
            Some(json!({"enabled": false}))
        );
        let read: WebhookBody = serde_json::from_value(json!({"name": "a"})).unwrap_or_default();
        assert_eq!((read.name.as_deref(), read.url), (Some("a"), None));
    }
}
