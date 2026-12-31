//! The automations domain: what Headla does when something happened. For now that is webhooks (issue #242): a person lists the
//! collections and events a webhook listens to, an item event starts the `webhooks.dispatch` job (written with the change, through the
//! outbox), which queues a `webhooks.deliver` job for each webhook that listens; that signs the body and sends it through the `webhook`
//! action, with retries and a back-off, and keeps a record of every attempt. Later automation actions are new files in `actions/`.

pub mod actions;
mod deliver;
mod jobs;
mod webhooks;

pub use deliver::Deliverer;
pub use jobs::{dispatch_of, events, rules, DeliverWebhook, DispatchWebhooks};
pub(crate) use webhooks::build;
pub use webhooks::{WebhookService, WithSecret, SECRET_PREFIX, SECRET_PURPOSE};

#[cfg(test)]
mod send_tests;
#[cfg(test)]
#[path = "automations_tests.rs"]
mod tests;
