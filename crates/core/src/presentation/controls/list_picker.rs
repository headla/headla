//! The `list-picker` control: the items of another collection that point at this one (a one-to-many).

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Sample, Script, Setup, BOX};

/// The options of the picker: how many items it lists at once.
pub type ListPickerOptions = Listed<Items>;

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[ITEMS_LISTED];

crate::presentation::entry::control_entry! {
    /// The `list-picker` control.
    ListPicker: "list-picker", order 171,
    meta: ("List picker", "A list of items of another collection, each picked from the items that exist.", "list-checks"),
    types: &[T::O2m],
    rank: |field_type, _| (field_type == T::O2m).then_some(1),
    normalize: |options, field| normal::<ListPickerOptions>(options, field),
}

impl ControlScript for ListPicker {
    fn script(&self) -> Script {
        Script::picked(
            Setup::Related("o2m"),
            BOX,
            [
                Sample { acts: &[Pick("[data-testid={id}] [role=checkbox]", "one")], shown: "one", stored: "[\"one\"]" },
                Sample { acts: &[Pick("[data-testid={id}] [role=checkbox]", "two")], shown: "one, two|two, one", stored: "[\"one\", \"two\"]|[\"two\", \"one\"]" },
                Sample { acts: &[Key("Space")], shown: "one|two", stored: "[\"one\"]|[\"two\"]" },
            ],
            &[Pick("[data-testid={id}] [role=checkbox]", "one")],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_is_between_one_and_two_hundred() {
        let field = FieldCtx { field_type: T::O2m, choices: &[] };
        assert_eq!(ENTRY.normalize(&Value::Null, &field), Ok(json!({"limit": 200})));
        assert!(ENTRY.normalize(&json!({"limit": 0}), &field).unwrap_err().contains("limit"));
    }
}
