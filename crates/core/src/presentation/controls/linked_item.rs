//! The `linked-item` control: the one item of another collection that a one-to-one links to.

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::Click, ControlScript, Script, Setup};

/// The options of the control: how many items it lists to choose from.
pub type LinkedItemOptions = Listed<Items>;

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[ITEMS_LISTED];

crate::presentation::entry::control_entry! {
    /// The `linked-item` control.
    LinkedItem: "linked-item", order 173,
    meta: ("Linked item", "The one item that is linked: choose it, make a new one, open it or unlink it.", "link-2"),
    types: &[T::O2o, T::O2oInverse],
    rank: |field_type, _| matches!(field_type, T::O2o | T::O2oInverse).then_some(1),
    normalize: |options, field| normal::<LinkedItemOptions>(options, field),
}

impl ControlScript for LinkedItem {
    /// Picked like a relation's item; Unlink empties it.
    fn script(&self) -> Script {
        let relation = super::relation::Relation.script();
        Script { setup: Setup::Related("o2o"), clear: &[Click("[data-testid={id}-unlink]")], ..relation }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_is_between_one_and_two_hundred() {
        let field = FieldCtx { field_type: T::O2o, choices: &[] };
        assert_eq!(ENTRY.normalize(&Value::Null, &field), Ok(json!({"limit": 200})));
        assert!(ENTRY.normalize(&json!({"limit": 0}), &field).unwrap_err().contains("limit"));
    }
}
