//! The system collections (issue #1378): what belongs to Headla and not to the project, and the route that reads and changes each. This is the
//! one list: `/collections` marks a collection by it, `/items` refuses by it, and a new collection cannot take a name of it.

use crate::error::{ApiError, ApiResult};

/// Every system collection: its name, and the route that reads it as the OpenAPI document writes it. The names are those of the routes, and
/// those the activity log gives what Headla itself keeps.
pub const SYSTEM_COLLECTIONS: [(&str, &str); 19] = [
    ("access_policies", "/access-policies"),
    ("activity", "/activity"),
    ("api_tokens", "/tokens"),
    ("collections", "/collections"),
    ("fields", "/fields"),
    (crate::files::COLLECTION, "/files"),
    ("grants", "/permissions"),
    ("indexes", "/indexes/{collection}"),
    ("jobs", "/jobs"),
    ("permissions", "/permissions"),
    ("project", "/settings"),
    ("relations", "/relations"),
    ("roles", "/roles"),
    ("row_policies", "/policies"),
    ("server", "/server/info"),
    ("sessions", "/auth/sessions"),
    ("settings", "/settings"),
    ("users", "/users"),
    ("webhooks", "/webhooks"),
];

/// The route of the system collection `name`; None for a collection of the project.
pub fn system_route(name: &str) -> Option<&'static str> {
    SYSTEM_COLLECTIONS
        .iter()
        .find(|(own, _)| *own == name)
        .map(|(_, route)| *route)
}

/// Does the collection `name` belong to Headla?
pub fn is_system(name: &str) -> bool {
    system_route(name).is_some()
}

/// Does the collection `name` stay as Headla made it, never renamed or deleted? `files` is the one system collection with items of its own, and
/// `/files` and `/assets` read it by name.
pub fn collection_stays(name: &str) -> bool {
    name == crate::files::COLLECTION
}

/// Has the collection `name` of the data model to be renamed? It has a name of the list and is not Headla's own: the project made it before the name
/// was reserved, so `/items` refuses it and Headla's own route answers under its name (issue #1470).
pub fn must_be_renamed(name: &str) -> bool {
    is_system(name) && !collection_stays(name)
}

/// Does `field` of `collection` stay, never renamed or deleted (issue #1447)? `/files` and `/assets` read the fields Headla gives every file
/// by name too; the fields a project adds beside them are its own.
pub fn field_stays(collection: &str, field: &str) -> bool {
    collection_stays(collection) && crate::files::is_own_field(field)
}

/// Refuse a change of the collection `name` when it stays; `done` says which in the message ("renamed", "deleted").
pub fn check_collection_may_go(name: &str, done: &str) -> ApiResult<()> {
    if !collection_stays(name) {
        return Ok(());
    }
    Err(ApiError::invalid_payload(format!(
        "\"{name}\" is a system collection and cannot be {done}."
    )))
}

/// Refuse a change of `field` of `collection` when it stays; `done` as in [`check_collection_may_go`].
pub fn check_field_may_go(collection: &str, field: &str, done: &str) -> ApiResult<()> {
    if !field_stays(collection, field) {
        return Ok(());
    }
    Err(ApiError::invalid_payload(format!(
        "\"{field}\" is a field Headla gives every item of \"{collection}\" and cannot be {done}."
    )))
}

/// A name no collection of a project may take: a system collection, or the start of the names of Headla's own tables.
pub fn is_reserved(name: &str) -> bool {
    is_system(name) || name.starts_with("headla_") || name.starts_with("_sqlx")
}

/// Why `/items` does not answer for `name`: it is a system collection, and the text names its route. None for a collection of the project.
pub fn items_refusal(name: &str) -> Option<ApiError> {
    system_route(name).map(|route| {
        ApiError::RouteNotFound(format!(
            "\"{name}\" is a system collection. Read and change it through {route}."
        ))
    })
}

#[cfg(test)]
#[path = "system_tests.rs"]
mod tests;
