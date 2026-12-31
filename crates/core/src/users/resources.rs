//! The resource of the users domain that grants apply to (`headla:users`).

use crate::access::{FieldRules, Resource, PRIVILEGES};

/// The fields of a person a grant to add or change people can be limited to (issue #1141): what a request can send.
pub const WRITE_FIELDS: [&str; 6] = [
    "email",
    "first_name",
    "last_name",
    "roles",
    "status",
    "password",
];

/// The fields of a person a grant to read people can be limited to (issue #1142). The `id` is always read. `UserService` applies such a
/// list to every answer that shows a person.
pub const FIELDS: [&str; 8] = [
    "email",
    "first_name",
    "last_name",
    "roles",
    "status",
    "last_access",
    "time_zone",
    "locked_until",
];

/// The resources, for the list the access domain collects.
pub const RESOURCES: &[Resource] = &[Resource {
    id: "headla:users",
    label: "Users",
    group: "main",
    actions: &PRIVILEGES,
    // A read shows no password and a change sets no sign-in time, so each has its own fields. Deleting a person takes the whole record.
    columns: &[
        FieldRules {
            privileges: &["select"],
            fields: &FIELDS,
        },
        FieldRules {
            privileges: &["insert", "update"],
            fields: &WRITE_FIELDS,
        },
    ],
    link: Some(super::link::USERS),
}];
