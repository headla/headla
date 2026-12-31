//! The options of the relation controls that the item form and the pickers read (issue #233).

use super::FieldInfo;
use crate::util::options::read;

/// The options of the relation controls.
#[derive(Default)]
struct RelationOptions {
    /// How many items of the other collection the control offers.
    limit: Option<u64>,
    /// Does a new item start with the signed-in person's own item (issue #317)?
    default_to_me: bool,
}

headla_wire::json_read!(RelationOptions {
    limit,
    default_to_me: default
});

impl FieldInfo {
    /// How many items of the other collection a relation control offers to choose from (the control's `limit`, 200 when it has none).
    pub fn relation_limit(&self) -> u64 {
        read::<RelationOptions>(&self.control_options)
            .limit
            .unwrap_or(200)
    }

    /// Does a new item start with the signed-in person's own item in this field (the control's `default_to_me`, issue #317)?
    pub fn defaults_to_me(&self) -> bool {
        read::<RelationOptions>(&self.control_options).default_to_me
    }
}
