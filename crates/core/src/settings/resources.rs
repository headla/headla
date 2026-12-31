//! The resource of the settings domain that grants apply to (`headla:settings`).

use crate::access::{FieldRules, Resource, PRIVILEGES};

/// The resources, for the list the access domain collects.
pub const RESOURCES: &[Resource] = &[Resource {
    id: "headla:settings",
    label: "Project settings",
    group: "project",
    actions: &PRIVILEGES,
    // Settings are only read and changed: nothing is added or deleted, so nothing would enforce a list there.
    columns: &[FieldRules {
        privileges: &["select", "update"],
        fields: &super::FIELDS,
    }],
    link: None,
}];
