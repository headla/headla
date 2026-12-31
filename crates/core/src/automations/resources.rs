//! The resource of the webhooks domain that grants apply to (`headla:webhooks`). Superusers hold every grant; nobody else holds one by
//! default, so only administrators manage webhooks unless an administrator says otherwise.

use crate::access::{Resource, PRIVILEGES};

/// The resources, for the list the access domain collects.
pub const RESOURCES: &[Resource] = &[Resource {
    id: "headla:webhooks",
    label: "Webhooks",
    group: "developer",
    actions: &PRIVILEGES,
    columns: &[],
    link: None,
}];
