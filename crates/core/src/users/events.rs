//! The events of the users domain: an account was created, changed or deleted.

use crate::jobs::EventSpec;

pub const CREATED: &str = "user.created";
pub const UPDATED: &str = "user.updated";
pub const DELETED: &str = "user.deleted";

/// The events, in the order the catalogue shows them.
pub const EVENTS: &[EventSpec] = &[
    EventSpec {
        name: CREATED,
        data: &["id"],
        publisher: "UserService",
        about: "An account was created (also by an invitation).",
    },
    EventSpec {
        name: UPDATED,
        data: &["id"],
        publisher: "UserService",
        about: "An account was changed.",
    },
    EventSpec {
        name: DELETED,
        data: &["id"],
        publisher: "UserService",
        about: "An account was deleted.",
    },
];
