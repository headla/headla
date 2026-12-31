//! The resource of the jobs domain that grants apply to (`headla:jobs`).

use crate::access::{Resource, PRIVILEGES};

/// The resources, for the list the access domain collects.
pub const RESOURCES: &[Resource] = &[Resource {
    id: "headla:jobs",
    label: "Background jobs",
    group: "system",
    actions: &PRIVILEGES,
    columns: &[],
    link: None,
}];
