//! The `dropdown` control: one value out of a list of choices.

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Sample, Script, Setup, BOX};
use std::collections::BTreeMap;

/// A dropdown: a colour for some of the choices.
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct DropdownOptions {
    pub colors: BTreeMap<String, String>,
}

impl Check for DropdownOptions {
    fn check(&self, field: &FieldCtx) -> Result<(), String> {
        check_colors(&self.colors, field.choices)
    }
}

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[COLORS];

crate::presentation::entry::control_entry! {
    /// The `dropdown` control.
    Dropdown: "dropdown", order 50,
    meta: ("Dropdown", "One value out of the choices of the field, with a colour for some of them.", "chevron-down"),
    types: &[T::String],
    rank: |field_type, has_choices| (field_type == T::String && has_choices).then_some(2),
    choices: true,
    normalize: |options, field| normal::<DropdownOptions>(options, field),
}

impl ControlScript for Dropdown {
    fn script(&self) -> Script {
        Script::picked(
            Setup::Field(T::String),
            BOX,
            [
                Sample { acts: &[Click(BOX), Click(".popover [role=option][data-value=green]")], shown: "Green", stored: "\"green\"" },
                Sample { acts: &[Click(BOX), Click(".popover [role=option][data-value=blue]")], shown: "Blue", stored: "\"blue\"" },
                Sample { acts: &[Key("ArrowDown"), Key("Enter")], shown: "Red", stored: "\"red\"" },
            ],
            &[Click("[data-testid={id}-clear]")],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_names_of_the_palette_for_choices_that_exist() {
        let choices = vec!["draft".to_string(), "live".to_string()];
        let field = FieldCtx { field_type: T::String, choices: &choices };
        let ok = json!({"colors": {"draft": "grey", "live": "green"}});
        assert_eq!(ENTRY.normalize(&ok, &field), Ok(ok.clone()));
        let pink = json!({"colors": {"live": "pink"}});
        assert!(ENTRY.normalize(&pink, &field).unwrap_err().contains("not a colour"));
        let gone = json!({"colors": {"gone": "red"}});
        assert!(ENTRY.normalize(&gone, &field).unwrap_err().contains("not one of the choices"));
        assert!(ENTRY.needs_choices());
    }
}
