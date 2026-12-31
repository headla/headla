//! The `toggle` control: yes or no.

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Sample, Script, Setup, BOX};

/// A toggle: the words next to it.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct ToggleOptions {
    pub label_on: String,
    pub label_off: String,
}

impl Default for ToggleOptions {
    fn default() -> Self {
        ToggleOptions {
            label_on: "Yes".into(),
            label_off: "No".into(),
        }
    }
}

impl Check for ToggleOptions {
    fn check(&self, _: &FieldCtx) -> Result<(), String> {
        short("label_on", &self.label_on, MAX_YES_NO_LEN)?;
        short("label_off", &self.label_off, MAX_YES_NO_LEN)
    }
}

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[
        option("label_on", "Words for yes in the form", OptionKind::Text),
        option("label_off", "Words for no in the form", OptionKind::Text),
    ];

crate::presentation::entry::control_entry! {
    /// The `toggle` control.
    Toggle: "toggle", order 90,
    meta: ("Toggle", "Yes or no, with the words you choose next to it.", "toggle-left"),
    types: &[T::Boolean],
    rank: |field_type, _| (field_type == T::Boolean).then_some(1),
    normalize: |options, field| normal::<ToggleOptions>(options, field),
}

impl ControlScript for Toggle {
    fn script(&self) -> Script {
        Script {
            setup: Setup::Field(T::Boolean),
            options: "{}",
            shows: BOX,
            entry: "",
            first: Sample { acts: &[Click(BOX)], shown: "true", stored: "true" },
            second: Sample { acts: &[Click(BOX)], shown: "false", stored: "false" },
            keys: Sample { acts: &[Key("Space")], shown: "true", stored: "true" },
            clear: &[],
            invalid: &[],
            invalid_in: &[],
            range: false,
            skip: &[("retype", "nothing is typed: a value is picked"), ("paste", "nothing is typed: a value is picked"), ("invalid", "only the values offered can be picked"), ("clear", "a switch is always on or off")],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_have_defaults_and_a_limit() {
        let field = FieldCtx { field_type: T::Boolean, choices: &[] };
        assert_eq!(
            ENTRY.normalize(&Value::Null, &field),
            Ok(json!({"label_on": "Yes", "label_off": "No"}))
        );
        assert!(ENTRY.normalize(&json!({"label_on": "x".repeat(41)}), &field).is_err());
    }
}
