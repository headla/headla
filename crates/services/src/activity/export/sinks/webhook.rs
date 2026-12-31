//! The `webhook` sink (`HEADLA_LOG_EXPORT_URL` with `HEADLA_LOG_EXPORT_SECRET`): each batch is a signed `POST`.

use crate::activity::export::{secret, Item, Sink, SinkKind, Values};
use crate::shared::clock::now_secs;
use async_trait::async_trait;
use headla_core::net::hosts::OutboundHosts;
use headla_core::presentation::OptionSpec;
use headla_core::transport::{export_check, Allowed};
use headla_core::Entry;
use headla_net::sign::signature;
use headla_net::{Client, SendError};
use std::sync::Arc;
use std::time::Duration;

/// How much of the receiver's answer is read (its text is not logged).
const MAX_ANSWER: usize = 64 * 1024;

/// A webhook: one `POST` of `{"version":1,"entries":[…]}` per batch, signed, with the first and the
/// last activity id of the batch in headers so a receiver can drop a batch it already has (a
/// delivery whose answer was lost is sent again: at least once).
pub struct WebhookSink {
    url: String,
    secret: String,
    client: Client,
}

impl std::fmt::Debug for WebhookSink {
    /// Names the type only: it holds the secret that signs the deliveries.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WebhookSink").finish_non_exhaustive()
    }
}

/// The longest a delivery may take.
const TIMEOUT: Duration = Duration::from_secs(15);

impl WebhookSink {
    pub fn new(url: &str, secret: &str) -> WebhookSink {
        WebhookSink {
            url: url.trim().to_string(),
            secret: secret.to_string(),
            // The operator names the receiver in a variable of its own, so it needs no place in the list of hosts.
            client: Client::new(OutboundHosts::only(url)),
        }
    }

    /// The body of a delivery.
    pub fn body(items: &[Item]) -> String {
        let lines: Vec<&str> = items.iter().map(|i| i.line.as_str()).collect();
        format!("{{\"version\":1,\"entries\":[{}]}}", lines.join(","))
    }

    async fn post(&self, items: &[Item]) -> Result<(), String> {
        let body = WebhookSink::body(items);
        let now = now_secs();
        let ids: Vec<i64> = items.iter().filter_map(|i| i.id).collect();
        let mut headers = vec![
            ("content-type", "application/json".to_string()),
            ("x-headla-timestamp", now.to_string()),
            ("x-headla-signature", signature(&self.secret, now, &body)),
        ];
        if let (Some(first), Some(last)) = (ids.first(), ids.last()) {
            headers.push(("x-headla-first-id", first.to_string()));
            headers.push(("x-headla-last-id", last.to_string()));
        }
        let answer = self
            .client
            .post(&self.url, &headers, body, MAX_ANSWER)
            .await
            .map_err(|e| match e {
                SendError::NoRoots => {
                    "the system has no root certificates to check https with".to_string()
                }
                SendError::Request(why) | SendError::Unreachable(why) => why,
            })?;
        if answer.status.is_success() {
            Ok(())
        } else {
            Err(format!("the receiver answered {}", answer.status))
        }
    }
}

#[async_trait]
impl Sink for WebhookSink {
    fn name(&self) -> &'static str {
        "webhook"
    }

    async fn deliver(&self, items: &[Item]) -> Result<(), String> {
        tokio::time::timeout(TIMEOUT, self.post(items))
            .await
            .map_err(|_| format!("no answer in {} seconds", TIMEOUT.as_secs()))?
    }
}

/// The kind of the `webhook` sink.
#[derive(Debug)]
pub struct Webhook;

pub static ENTRY: Webhook = Webhook;

impl Entry for Webhook {
    fn id(&self) -> &'static str {
        "webhook"
    }

    fn order(&self) -> u16 {
        20
    }
}

/// The shortest secret that signs a webhook (the length of a 128-bit key in hexadecimal).
pub const MIN_SECRET: usize = 32;

/// The variables of the webhook sink.
const URL: &str = "HEADLA_LOG_EXPORT_URL";
const SECRET: &str = "HEADLA_LOG_EXPORT_SECRET";

const OPTIONS: &[OptionSpec] = &[
    // The address of a receiver often holds a token.
    secret(URL, "The address that gets each batch"),
    secret(SECRET, "The key that signs every delivery"),
];

impl SinkKind for Webhook {
    fn about(&self) -> &'static str {
        "A webhook: each batch is one `POST` of `{\"version\":1,\"entries\":[…]}` signed with HMAC-SHA256. The address is `https://` to another machine (`http://` only on this machine, or when `export` or the host is named in `HEADLA_ALLOW_PLAINTEXT`), and the secret is at least 32 characters (`openssl rand -hex 32`) and required with the address: the start fails without it."
    }

    fn options(&self) -> &'static [OptionSpec] {
        OPTIONS
    }

    fn build(&self, values: &Values) -> Option<Arc<dyn Sink>> {
        let (url, secret) = (values.get(URL)?, values.get(SECRET)?);
        Some(Arc::new(WebhookSink::new(url, secret)))
    }

    /// A webhook needs a secret of at least [`MIN_SECRET`] characters and an `https://` address (or `http://` on this machine, or
    /// named in `HEADLA_ALLOW_PLAINTEXT`).
    fn check(&self, values: &Values, allowed: &Allowed) -> Result<Option<String>, String> {
        let Some(url) = values.get(URL) else {
            return Ok(None);
        };
        if !(url.starts_with("https://") || url.starts_with("http://")) {
            return Err(format!("{URL} must start with https:// (or http://)"));
        }
        match values.get(SECRET) {
            Some(s) if s.len() >= MIN_SECRET => {}
            _ => {
                return Err(format!(
                    "{URL} needs {SECRET} of at least {MIN_SECRET} characters (`openssl rand -hex 32`): every delivery is signed with it"
                ))
            }
        }
        export_check(url, allowed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_delivery_is_one_json_object_with_the_entries_in_order() {
        let items = [
            Item {
                line: "{\"kind\":\"activity\",\"id\":1}".into(),
                id: Some(1),
            },
            Item {
                line: "{\"kind\":\"security\",\"seq\":1}".into(),
                id: None,
            },
        ];
        let body = WebhookSink::body(&items);
        let v: serde_json::Value = serde_json::from_str(&body).unwrap_or_default();
        assert_eq!(v["version"], 1);
        assert_eq!(v["entries"][0]["id"], 1);
        assert_eq!(v["entries"][1]["kind"], "security");
    }
}
