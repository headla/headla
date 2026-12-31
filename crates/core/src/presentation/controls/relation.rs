//! The `relation` control: an item of another collection.

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Sample, Script, Setup, BOX};

/// A relation picker: how many items it lists at once.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct RelationOptions {
    pub limit: u32,
    /// A new item starts with the signed-in person's own item picked, and the list offers it first (issue #317).
    pub default_to_me: bool,
}

impl Default for RelationOptions {
    fn default() -> Self {
        RelationOptions { limit: 200, default_to_me: false }
    }
}

impl Check for RelationOptions {
    fn check(&self, _: &FieldCtx) -> Result<(), String> {
        within("limit", self.limit, 1, 200)
    }
}

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[
    ITEMS_LISTED,
    option("default_to_me", "Start with the signed-in person's own item", OptionKind::Bool(false)),
];

crate::presentation::entry::control_entry! {
    /// The `relation` control.
    Relation: "relation", order 170,
    meta: ("Relation picker", "An item of another collection, picked from a list.", "link"),
    types: &[T::M2o],
    rank: |field_type, _| (field_type == T::M2o).then_some(1),
    normalize: |options, field| normal::<RelationOptions>(options, field),
}

impl ControlScript for Relation {
    fn script(&self) -> Script {
        Script::picked(
            Setup::Related("m2o"),
            BOX,
            [
                Sample { acts: &[Click(BOX), Pick(".popover [role=option]", "one")], shown: "one", stored: "\"one\"" },
                Sample { acts: &[Click(BOX), Pick(".popover [role=option]", "two")], shown: "two", stored: "\"two\"" },
                Sample { acts: &[Key("ArrowDown"), Key("Enter")], shown: "one|two", stored: "\"one\"|\"two\"" },
            ],
            &[Click("[data-testid={id}-clear]")],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_is_between_one_and_two_hundred() {
        let field = FieldCtx { field_type: T::M2o, choices: &[] };
        assert_eq!(ENTRY.normalize(&Value::Null, &field), Ok(json!({"limit": 200, "default_to_me": false})));
        assert!(ENTRY.normalize(&json!({"limit": 0}), &field).unwrap_err().contains("limit"));
    }
}
