//! `/webhooks`: the webhooks of the project, their key, a test delivery and the latest deliveries.

use crate::api::enc;
use crate::api::typed::{ask, bare, read, send};
use crate::app::state::AppState;
use headla_wire::automations::{Delivery, Webhook, WebhookBody};

/// Every webhook, newest first (never with a key).
pub async fn all(st: AppState) -> Result<Vec<Webhook>, String> {
    read(st, "/webhooks").await
}

pub async fn one(st: AppState, id: &str) -> Result<Webhook, String> {
    read(st, &format!("/webhooks/{}", enc(id))).await
}

/// Make a webhook. The answer holds its `secret`, which exists only this once.
pub async fn create(st: AppState, body: &WebhookBody) -> Result<Webhook, String> {
    send(st, "POST", "/webhooks", body).await
}

pub async fn update(st: AppState, id: &str, body: &WebhookBody) -> Result<Webhook, String> {
    send(st, "PATCH", &format!("/webhooks/{}", enc(id)), body).await
}

pub async fn delete(st: AppState, id: &str) -> Result<(), String> {
    bare(st, "DELETE", &format!("/webhooks/{}", enc(id))).await
}

/// A new key; the answer holds it, once.
pub async fn renew_secret(st: AppState, id: &str) -> Result<Webhook, String> {
    ask(st, "POST", &format!("/webhooks/{}/secret", enc(id))).await
}

/// Send a test delivery now: the answer is the record of the attempt.
pub async fn send_test(st: AppState, id: &str) -> Result<Delivery, String> {
    ask(st, "POST", &format!("/webhooks/{}/test", enc(id))).await
}

/// The latest attempts to deliver, newest first.
pub async fn deliveries(st: AppState, id: &str) -> Result<Vec<Delivery>, String> {
    read(st, &format!("/webhooks/{}/deliveries", enc(id))).await
}
