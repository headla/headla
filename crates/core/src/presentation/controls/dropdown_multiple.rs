//! The `dropdown-multiple` control: several values out of a list of choices, stored as a list.

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Sample, Script, Setup, BOX};
use crate::presentation::options::check_count;
use std::collections::BTreeMap;

/// Several choices in a dropdown: a colour for some, and how many.
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct MultiOptions {
    pub colors: BTreeMap<String, String>,
    pub min: Option<u32>,
    pub max: Option<u32>,
}

impl Check for MultiOptions {
    fn check(&self, field: &FieldCtx) -> Result<(), String> {
        check_colors(&self.colors, field.choices)?;
        check_count(self.min, self.max)
    }
}

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[
    COLORS,
    FEWEST_CHOICES,
    MOST_CHOICES,
];

crate::presentation::entry::control_entry! {
    /// The `dropdown-multiple` control.
    DropdownMultiple: "dropdown-multiple", order 60,
    meta: ("Dropdown (several)", "Several of the choices of the field, in a dropdown, stored as a list.", "list-checks"),
    types: &[T::Json],
    rank: |_, _| None,
    choices: true,
    list: true,
    normalize: |options, field| normal::<MultiOptions>(options, field),
    check: several_value,
}

impl ControlScript for DropdownMultiple {
    fn script(&self) -> Script {
        Script::picked(
            Setup::Field(T::Json),
            BOX,
            [
                Sample { acts: &[Click("[data-testid={id}-open]"), Click(".popover [role=option][data-value=green]"), Key("Escape")], shown: "Green", stored: "[\"green\"]" },
                Sample { acts: &[Click("[data-testid={id}-open]"), Click(".popover [role=option][data-value=blue]"), Key("Escape")], shown: "Green Blue", stored: "[\"green\", \"blue\"]" },
                Sample { acts: &[Key("Enter"), Key("ArrowDown"), Key("Enter"), Key("Escape")], shown: "Green", stored: "[\"green\"]" },
            ],
            &[Click("[data-testid={id}-open]"), Click("[data-testid={id}-none]"), Key("Escape")],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_are_from_the_list_without_repeats_and_counted() {
        let choices: Vec<String> = ["a", "b", "c"].iter().map(|s| s.to_string()).collect();
        let field = FieldCtx { field_type: T::Json, choices: &choices };
        let opts = ENTRY.normalize(&json!({"min": 1, "max": 2}), &field).unwrap_or_default();
        let env = CleanEnv::default();
        let check = |v: Value| ENTRY.check_value(v, &opts, &field, &env);
        assert_eq!(check(json!(["a", "a", "b"])), Ok(json!(["a", "b"])));
        assert!(check(json!(["z"])).unwrap_err().contains("choices"));
        assert!(check(json!([])).unwrap_err().contains("at least 1"));
        assert!(check(json!(["a", "b", "c"])).unwrap_err().contains("at most 2"));
        assert!(ENTRY.normalize(&json!({"min": 3, "max": 2}), &field).is_err());
    }
}
