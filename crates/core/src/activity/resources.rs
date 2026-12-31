//! The resource of the activity domain that grants apply to (`headla:activity`).

use crate::access::{Resource, PRIVILEGES};

/// The resources, for the list the access domain collects.
pub const RESOURCES: &[Resource] = &[Resource {
    id: "headla:activity",
    label: "Activity",
    group: "main",
    actions: &PRIVILEGES,
    columns: &[],
    link: None,
}];
