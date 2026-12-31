//! The resource of the auth domain that grants apply to (`headla:tokens`).

use crate::access::{Resource, PRIVILEGES};

/// The resources, for the list the access domain collects.
pub const RESOURCES: &[Resource] = &[Resource {
    id: "headla:tokens",
    label: "API tokens",
    group: "developer",
    actions: &PRIVILEGES,
    columns: &[],
    link: None,
}];
