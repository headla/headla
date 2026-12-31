//! The `webhook` action: one signed `POST` of the body to an address. The signature is HMAC-SHA256 over `{timestamp}.{body}` with the
//! key of the webhook (`X-Headla-Signature: sha256=<hex>`, `X-Headla-Timestamp`), so a receiver can check who sent it and refuse a
//! delivery that is played again later; `X-Headla-Delivery` is the same for every attempt of one delivery.

use super::{Action, Call, Outcome};
use async_trait::async_trait;
use headla_core::Entry;
use headla_net::sign::signature;
use headla_net::{Client, SendError};
use std::time::Duration;

/// How much of the receiver's answer is read (it is not kept).
const MAX_ANSWER: usize = 16 * 1024;
/// The longest an attempt may take.
pub const TIMEOUT: Duration = Duration::from_secs(10);

/// The kind of the `webhook` action.
#[derive(Debug)]
pub struct Webhook;

pub static ENTRY: Webhook = Webhook;

impl Entry for Webhook {
    fn id(&self) -> &'static str {
        "webhook"
    }

    fn order(&self) -> u16 {
        10
    }
}

fn failed(why: String) -> Outcome {
    Outcome {
        http_status: None,
        error: Some(why),
    }
}

#[async_trait]
impl Action for Webhook {
    async fn run(&self, client: &Client, call: &Call<'_>) -> Outcome {
        let headers = [
            ("content-type", "application/json".to_string()),
            ("user-agent", "Headla-Webhooks/1".to_string()),
            ("x-headla-event", call.event.to_string()),
            ("x-headla-delivery", call.delivery.to_string()),
            ("x-headla-timestamp", call.time.to_string()),
            (
                "x-headla-signature",
                signature(call.secret, call.time, call.body),
            ),
        ];
        let sent = client.post(call.url, &headers, call.body.to_string(), MAX_ANSWER);
        match tokio::time::timeout(TIMEOUT, sent).await {
            Err(_) => failed(format!("no answer in {} seconds", TIMEOUT.as_secs())),
            Ok(Err(SendError::NoRoots)) => {
                failed("the system has no root certificates to check https with".into())
            }
            Ok(Err(SendError::Request(why) | SendError::Unreachable(why))) => failed(why),
            Ok(Ok(answer)) if answer.status.is_success() => Outcome {
                http_status: Some(answer.status.as_u16()),
                error: None,
            },
            Ok(Ok(answer)) => Outcome {
                http_status: Some(answer.status.as_u16()),
                error: Some(format!("the receiver answered {}", answer.status)),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    //! Closest existing test: `a_receiver_that_fails_or_cannot_be_reached_is_a_failed_delivery_with_a_reason_and_no_body`, which sends
    //! through the services, where a test cannot say where a host name leads.

    use super::*;
    use headla_core::net::hosts::OutboundHosts;
    use headla_testkit::receiver::Receiver;
    use std::net::IpAddr;
    use std::sync::Arc;

    #[tokio::test]
    async fn a_webhook_whose_name_leads_to_an_unsuitable_address_fails_and_sends_nothing() {
        let receiver = Receiver::start(&[], 204).await;
        // 0.0.0.0 reaches the receiver on this machine, so a call that is not refused is heard.
        let client = Client::with_lookup(OutboundHosts::Every, Arc::new(|_| {
            Ok(vec![
                IpAddr::from([0, 0, 0, 0]),
                IpAddr::from([169, 254, 169, 254]),
            ])
        }));
        let call = Call {
            url: &receiver.url.replace("127.0.0.1", "hooks.example.com"),
            body: "{}",
            secret: "whsec_test",
            delivery: "1",
            event: "webhook.test",
            time: 1,
        };
        let outcome = Webhook.run(&client, &call).await;
        assert_eq!(outcome.http_status, None);
        let why = outcome.error.unwrap_or_default();
        assert!(why.contains("does not call"), "{why}");
        assert!(receiver.seen().is_empty());
    }
}
