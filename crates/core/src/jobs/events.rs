//! The catalogue of events: what happened, with its data and who publishes it. Each domain lists its own events
//! (`<domain>/events.rs`: the names as constants and an `EVENTS` list); this collects them. Subscribers and
//! the rules that turn an event into a job spell a name the way the constant does (`headla_events::names`), and
//! `docs/reference/events.md` is written from this list.

use crate::{items, users};

/// An event a service publishes after a change is committed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EventSpec {
    /// `thing.happened`.
    pub name: &'static str,
    /// The keys of its data: ids, never secrets or whole records.
    pub data: &'static [&'static str],
    /// The service that publishes it.
    pub publisher: &'static str,
    /// One sentence on when it happens.
    pub about: &'static str,
}

/// Every event of every domain, in the order of the domains.
pub fn catalogue() -> Vec<&'static EventSpec> {
    [items::events::EVENTS, users::events::EVENTS]
        .into_iter()
        .flat_map(|list| list.iter())
        .collect()
}

#[cfg(test)]
mod events_tests {
    use super::*;

    #[test]
    fn the_catalogue_lists_the_six_events_once_each_with_its_data() {
        let names: Vec<&str> = catalogue().iter().map(|e| e.name).collect();
        assert_eq!(
            names,
            [
                "item.created",
                "item.updated",
                "item.deleted",
                "user.created",
                "user.updated",
                "user.deleted"
            ]
        );
        let mut sorted = names.clone();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted.len(), names.len(), "no event is listed twice");
        for e in catalogue() {
            assert!(
                !e.data.is_empty() && !e.publisher.is_empty() && !e.about.is_empty(),
                "{}",
                e.name
            );
            assert!(e.name.split_once('.').is_some(), "{}", e.name);
        }
    }
}
