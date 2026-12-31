//! The resource of the model domain that grants apply to (`headla:schema`).

use crate::access::{Resource, PRIVILEGES};

/// The resources, for the list the access domain collects.
pub const RESOURCES: &[Resource] = &[Resource {
    id: "headla:schema",
    label: "Data model",
    group: "data",
    actions: &PRIVILEGES,
    columns: &[],
    link: None,
}];
