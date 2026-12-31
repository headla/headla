//! The actions of the automations domain: what Headla does when something happened. One module per action in this folder, each with
//! `pub static ENTRY` of a type that implements `Action`; the list is generated from the folder (`headla-registry-build`), so a new
//! action is a new file and edits no existing one. The first and only one so far is `webhook`: a signed `POST` to an address.

use async_trait::async_trait;
use headla_core::{Entry, Registry};
use headla_net::Client;

include!(concat!(env!("OUT_DIR"), "/actions.rs"));

/// What an action is asked to do once: where, with which body, signed with which key.
#[derive(Debug)]
pub struct Call<'a> {
    pub url: &'a str,
    pub body: &'a str,
    /// The key that signs the body; never logged.
    pub secret: &'a str,
    /// The id of the delivery (the same for every attempt of it).
    pub delivery: &'a str,
    /// The event the body is about (`item.created`, `webhook.test`).
    pub event: &'a str,
    /// Seconds since 1970; the signature covers it.
    pub time: u64,
}

/// How an attempt ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Outcome {
    /// The status the receiver answered with, when it answered.
    pub http_status: Option<u16>,
    /// Why the attempt failed (None when it did not); never the receiver's body.
    pub error: Option<String>,
}

impl Outcome {
    pub fn ok(&self) -> bool {
        self.error.is_none()
    }
}

/// One action.
#[async_trait]
pub trait Action: Entry {
    /// Do it once and say how it ended. A failure is a value, not a panic: the caller retries it.
    async fn run(&self, client: &Client, call: &Call<'_>) -> Outcome;
}

/// The built-in actions as a registry of their own.
pub fn builtin() -> Registry<dyn Action> {
    Registry::new(entries())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_built_in_actions_are_the_webhook_and_no_id_is_taken_twice() {
        let all = builtin();
        assert_eq!(all.ids().collect::<Vec<_>>(), ["webhook"]);
        assert!(all.duplicate_ids().is_empty());
        assert!(all.get("webhook").is_some());
    }
}
