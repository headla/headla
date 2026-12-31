//! A webhook as the API and the admin show it, the body that makes or changes one, and what one delivery of it looks like (the body that
//! is sent to the receiver and the record that is kept of the attempt). The secret that signs a webhook is never part of the model: it is
//! shown once, in the answer that makes the webhook.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// The events a webhook can listen to, in the order they are shown. Each is an item event: `created` is `item.created`.
pub const WEBHOOK_EVENTS: [&str; 3] = ["created", "updated", "deleted"];

/// The event name the bus and the outbox use for the webhook event `event` (`created` is `item.created`).
pub fn item_event(event: &str) -> Option<&'static str> {
    match event {
        "created" => Some(crate::items::events::CREATED),
        "updated" => Some(crate::items::events::UPDATED),
        "deleted" => Some(crate::items::events::DELETED),
        _ => None,
    }
}

/// The webhook event (`created`) of an item event name (`item.created`).
pub fn webhook_event(item_event: &str) -> Option<&'static str> {
    WEBHOOK_EVENTS
        .into_iter()
        .find(|e| self::item_event(e) == Some(item_event))
}

/// How many attempts of each webhook the list of deliveries keeps (the newest).
pub const KEEP_DELIVERIES: i64 = 100;

/// The event name of a delivery that a person asks for with "Send test".
pub const TEST_EVENT: &str = "webhook.test";

/// One webhook as listed (never the secret).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Webhook {
    pub id: String,
    pub name: String,
    pub url: String,
    /// The collections it listens to; none listed means every collection.
    pub collections: Vec<String>,
    /// Which of [`WEBHOOK_EVENTS`] it listens to.
    pub events: Vec<String>,
    pub enabled: bool,
    pub created: String,
    pub updated: String,
}

/// What a person gives to make a webhook or to change one: `None` leaves a field out (a new webhook needs a name, an address and
/// events; a change leaves out what stays as it is). [`check_webhook_patch`](super::check_webhook_patch) checks it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WebhookPatch {
    pub name: Option<String>,
    pub url: Option<String>,
    pub collections: Option<Vec<String>>,
    pub events: Option<Vec<String>>,
    pub enabled: Option<bool>,
}

/// One attempt to deliver, as the list of deliveries shows it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Delivery {
    pub id: String,
    pub webhook: String,
    /// The id the receiver also gets in the body (`delivery`); all attempts of one delivery share it.
    pub delivery: String,
    /// `item.created`, `item.updated`, `item.deleted` or [`TEST_EVENT`].
    pub event: String,
    pub collection: Option<String>,
    pub item: Option<String>,
    /// Which attempt of the delivery this is, from 1.
    pub attempt: u32,
    /// `ok` (the receiver answered with a success status), `retry` (it failed and will be tried again) or `failed` (it failed and
    /// no attempts are left).
    pub status: String,
    /// The status the receiver answered with, when it answered.
    pub http_status: Option<u16>,
    /// Why the attempt failed (never the receiver's body).
    pub error: Option<String>,
    pub at: String,
    pub duration_ms: u64,
}

/// What a delivery is about: the event, the collection and the item key. The body that is sent has these and the time.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Happened {
    pub event: String,
    pub collection: Option<String>,
    pub item: Option<crate::items::Key>,
}

/// The body of a delivery: small and the same for every receiver. It names the event, the collection, the item key and the time and
/// carries the id of the delivery (`delivery`), which stays the same when an attempt is repeated, so a receiver can ignore a repeat.
pub fn delivery_body(what: &Happened, delivery: &str, time: &str) -> String {
    json!({
        "event": what.event,
        "collection": what.collection,
        "item": what.item,
        "time": time,
        "delivery": delivery,
    })
    .to_string()
}

/// The same body as JSON (for the tests and the receivers of the self-test).
pub fn delivery_value(body: &str) -> Value {
    serde_json::from_str(body).unwrap_or(Value::Null)
}
