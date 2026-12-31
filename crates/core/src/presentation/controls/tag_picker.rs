//! The `tag-picker` control: items of another collection linked through a junction (a many-to-many).

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Sample, Script, Setup, BOX};

/// The options of the picker: how many items it lists at once.
pub type TagPickerOptions = Listed<Items>;

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[ITEMS_LISTED];

crate::presentation::entry::control_entry! {
    /// The `tag-picker` control.
    TagPicker: "tag-picker", order 172,
    meta: ("Tag picker", "Items of another collection linked as tags, added by typing and taken away one by one.", "tags"),
    types: &[T::M2m],
    rank: |field_type, _| (field_type == T::M2m).then_some(1),
    normalize: |options, field| normal::<TagPickerOptions>(options, field),
}

impl ControlScript for TagPicker {
    fn script(&self) -> Script {
        Script::picked(
            Setup::Related("m2m"),
            BOX,
            [
                Sample { acts: &[Click("[data-testid={id}-open]"), Pick(".popover [role=option]", "one"), Key("Escape")], shown: "one", stored: "[\"one\"]" },
                Sample { acts: &[Click("[data-testid={id}-open]"), Pick(".popover [role=option]", "two"), Key("Escape")], shown: "one two|two one", stored: "[\"one\", \"two\"]|[\"two\", \"one\"]" },
                Sample { acts: &[Key("Enter"), Key("ArrowDown"), Key("Enter"), Key("Escape")], shown: "one|two", stored: "[\"one\"]|[\"two\"]" },
            ],
            &[Click("[data-testid={id}-open]"), Key("Backspace"), Key("Escape")],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limit_is_between_one_and_two_hundred() {
        let field = FieldCtx { field_type: T::M2m, choices: &[] };
        assert_eq!(ENTRY.normalize(&Value::Null, &field), Ok(json!({"limit": 200})));
        assert!(ENTRY.normalize(&json!({"limit": 0}), &field).unwrap_err().contains("limit"));
    }
}
