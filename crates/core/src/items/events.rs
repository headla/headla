//! The events of the items domain: an item of a collection was created, changed or deleted.

use crate::jobs::EventSpec;

pub const CREATED: &str = "item.created";
pub const UPDATED: &str = "item.updated";
pub const DELETED: &str = "item.deleted";

/// The events, in the order the catalogue shows them.
pub const EVENTS: &[EventSpec] = &[
    EventSpec {
        name: CREATED,
        data: &["collection", "id"],
        publisher: "ItemService",
        about: "An item of a collection was created.",
    },
    EventSpec {
        name: UPDATED,
        data: &["collection", "id"],
        publisher: "ItemService",
        about: "An item of a collection was changed.",
    },
    EventSpec {
        name: DELETED,
        data: &["collection", "id"],
        publisher: "ItemService",
        about: "An item of a collection was deleted.",
    },
];
