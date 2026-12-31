//! The `checkboxes` control: several values out of a list of choices, all shown, stored as a list.

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Sample, Script, Setup, BOX};
use crate::presentation::options::{check_count, Layout};

/// Several choices as checkboxes: the layout, and how many.
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct CheckboxesOptions {
    pub layout: Layout,
    pub min: Option<u32>,
    pub max: Option<u32>,
}

impl Check for CheckboxesOptions {
    fn check(&self, _: &FieldCtx) -> Result<(), String> {
        check_count(self.min, self.max)
    }
}

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[
    LAYOUT,
    FEWEST_CHOICES,
    MOST_CHOICES,
];

crate::presentation::entry::control_entry! {
    /// The `checkboxes` control.
    Checkboxes: "checkboxes", order 80,
    meta: ("Checkboxes", "Several of the choices of the field, all shown at once, stored as a list.", "square-check"),
    types: &[T::Json],
    rank: |_, _| None,
    choices: true,
    list: true,
    normalize: |options, field| normal::<CheckboxesOptions>(options, field),
    check: several_value,
}

impl ControlScript for Checkboxes {
    fn script(&self) -> Script {
        Script::picked(
            Setup::Field(T::Json),
            BOX,
            [
                Sample { acts: &[Click("[data-testid={id}-green]")], shown: "Green", stored: "[\"green\"]" },
                Sample { acts: &[Click("[data-testid={id}-blue]")], shown: "Green, Blue", stored: "[\"green\", \"blue\"]" },
                Sample { acts: &[Key("Space")], shown: "Red", stored: "[\"red\"]" },
            ],
            &[Click("[data-testid={id}-green]")],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn choices_are_checked_like_the_dropdown_with_several() {
        let choices = vec!["web".to_string(), "mail".to_string()];
        let field = FieldCtx { field_type: T::Json, choices: &choices };
        let opts = ENTRY.normalize(&Value::Null, &field).unwrap_or_default();
        let env = CleanEnv::default();
        assert_eq!(
            ENTRY.check_value(json!(["web", "web", "mail"]), &opts, &field, &env),
            Ok(json!(["web", "mail"]))
        );
        assert!(ENTRY.check_value(json!(["fax"]), &opts, &field, &env).is_err());
    }
}
