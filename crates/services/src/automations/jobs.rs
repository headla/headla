//! The two jobs of a webhook. `webhooks.dispatch` is queued for every item event (by the outbox relay, so a committed change is never
//! lost): it finds the webhooks that listen and queues one `webhooks.deliver` for each, once per webhook however often it runs.
//! `webhooks.deliver` makes one delivery to one webhook; it fails and is run again after a growing wait until its attempts are used up.

use headla_core::automations::Happened;
use headla_core::events::catalogue;
use headla_events::Event;
use headla_jobs::{Job, Rules};
use serde::{Deserialize, Serialize};

/// An item event that webhooks may listen to: find the webhooks and queue their deliveries.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DispatchWebhooks {
    /// One id for the event, so a repeated run queues each delivery once.
    pub uid: String,
    pub what: Happened,
    /// When it was handed to the jobs (RFC 3339, UTC).
    pub time: String,
}

impl Job for DispatchWebhooks {
    const NAME: &'static str = "webhooks.dispatch";
    const MAX_ATTEMPTS: u32 = 5;
}

/// One delivery to one webhook.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeliverWebhook {
    pub webhook: String,
    /// The id of the delivery: the same for every attempt, and in the body the receiver gets.
    pub uid: String,
    pub what: Happened,
    pub time: String,
}

/// The runs of one delivery: the first, and five more after 5, 10, 20, 40 and 80 seconds (about, with jitter).
pub const MOST_RUNS: u32 = 6;

impl Job for DeliverWebhook {
    const NAME: &'static str = "webhooks.deliver";
    const MAX_ATTEMPTS: u32 = MOST_RUNS;
}

/// The job an item event starts (None for an event that is not about an item).
pub fn dispatch_of(e: &Event) -> Option<DispatchWebhooks> {
    let collection = e.data.get("collection")?.as_str()?.to_string();
    let item = headla_core::Key::read_value(e.data.get("id")?)?;
    Some(DispatchWebhooks {
        uid: headla_core::items::system_id(),
        what: Happened {
            event: e.name.clone(),
            collection: Some(collection),
            item: Some(item),
        },
        time: crate::shared::clock::iso_now(),
    })
}

/// The events that start webhooks: the item events of the catalogue.
pub fn events() -> Vec<&'static str> {
    catalogue()
        .into_iter()
        .map(|e| e.name)
        .filter(|n| n.starts_with("item."))
        .collect()
}

/// The rules the outbox relay follows: every item event queues `webhooks.dispatch`.
pub fn rules() -> Rules {
    events()
        .into_iter()
        .fold(Rules::new(), |rules, name| rules.on(name, dispatch_of))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_event_starts_a_dispatch_and_another_event_does_not() {
        let e = Event::item(
            "item.updated",
            "articles",
            headla_core::Key::Number(7),
            (None, None),
        );
        let job = dispatch_of(&e).map(|j| (j.what.clone(), j.time.ends_with('Z')));
        assert_eq!(
            job,
            Some((
                Happened {
                    event: "item.updated".into(),
                    collection: Some("articles".into()),
                    item: Some(headla_core::Key::Number(7))
                },
                true
            ))
        );
        assert!(dispatch_of(&Event::user("user.created", "u1", (None, None))).is_none());
        assert_eq!(events(), ["item.created", "item.updated", "item.deleted"]);
        assert!(!rules().is_empty());
    }

    #[test]
    fn the_jobs_never_change_their_names_and_deliver_has_six_runs() {
        assert_eq!(DispatchWebhooks::NAME, "webhooks.dispatch");
        assert_eq!(DeliverWebhook::NAME, "webhooks.deliver");
        assert_eq!(DeliverWebhook::MAX_ATTEMPTS, 6);
    }
}
