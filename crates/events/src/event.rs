//! The event: a name and a small JSON body.

use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// Every event name, so publishers and subscribers spell them the same way. The names are declared by the
/// domains (`headla_core::items::events`, `headla_core::users::events`), which also list them in the catalogue
/// (`headla_core::event_catalogue`); they are re-exported here under the names callers have always used.
pub mod names {
    pub use headla_core::items::events::{
        CREATED as ITEM_CREATED, DELETED as ITEM_DELETED, UPDATED as ITEM_UPDATED,
    };
    pub use headla_core::users::events::{
        CREATED as USER_CREATED, DELETED as USER_DELETED, UPDATED as USER_UPDATED,
    };
}

/// Something that happened, after it was committed.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Event {
    /// `thing.happened`, one of [`names`].
    pub name: String,
    /// What it is about: ids, never secrets or whole records.
    pub data: Value,
    /// The user who caused it (None for Headla itself or an API token).
    pub user: Option<String>,
    /// The request that caused it (`x-request-id`).
    pub request: Option<String>,
}

impl Event {
    pub fn new(name: &str, data: Value, user: Option<String>, request: Option<String>) -> Event {
        Event {
            name: name.into(),
            data,
            user,
            request,
        }
    }

    /// An item of `collection` changed: `item.created`, `item.updated` or `item.deleted`.
    pub fn item(
        name: &str,
        collection: &str,
        id: headla_core::Key,
        by: (Option<String>, Option<String>),
    ) -> Event {
        let data = json!({"collection": collection, "id": id.to_value()});
        Event::new(name, data, by.0, by.1)
    }

    /// A user changed: `user.created`, `user.updated` or `user.deleted`.
    pub fn user(name: &str, id: &str, by: (Option<String>, Option<String>)) -> Event {
        Event::new(name, json!({"id": id}), by.0, by.1)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_item_event_names_the_collection_and_the_id_only() {
        let e = Event::item(
            names::ITEM_CREATED,
            "articles",
            headla_core::Key::Number(7),
            (Some("u1".into()), None),
        );
        assert_eq!(e.name, "item.created");
        assert_eq!(e.data, json!({"collection": "articles", "id": 7}));
        assert_eq!(e.user.as_deref(), Some("u1"));
    }

    #[test]
    fn a_user_event_carries_the_id() {
        let e = Event::user(names::USER_DELETED, "u9", (None, Some("req-1".into())));
        assert_eq!(
            (e.name.as_str(), e.data["id"].as_str()),
            ("user.deleted", Some("u9"))
        );
        assert_eq!(e.request.as_deref(), Some("req-1"));
    }

    #[test]
    fn events_round_trip_through_json() {
        let e = Event::item(
            names::ITEM_UPDATED,
            "a",
            headla_core::Key::Number(1),
            (None, None),
        );
        let back: Event = serde_json::from_value(serde_json::to_value(&e).unwrap_or_default())
            .unwrap_or_else(|_| Event::new("", Value::Null, None, None));
        assert_eq!(back, e);
    }

    #[test]
    fn names_are_thing_dot_verb() {
        for n in [
            names::ITEM_CREATED,
            names::ITEM_UPDATED,
            names::ITEM_DELETED,
            names::USER_CREATED,
            names::USER_UPDATED,
            names::USER_DELETED,
        ] {
            assert_eq!(n.split('.').count(), 2, "{n}");
        }
    }
}
