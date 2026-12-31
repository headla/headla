//! The `radio` control: one value out of a list of choices, all shown.

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Sample, Script, Setup, BOX};
use crate::presentation::options::Layout;

/// Radio buttons.
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct RadioOptions {
    pub layout: Layout,
}

impl Check for RadioOptions {
    fn check(&self, _: &FieldCtx) -> Result<(), String> {
        Ok(())
    }
}

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[LAYOUT];

crate::presentation::entry::control_entry! {
    /// The `radio` control.
    Radio: "radio", order 70,
    meta: ("Radio buttons", "One of the choices of the field, all shown at once.", "circle-dot"),
    types: &[T::String],
    rank: |_, _| None,
    choices: true,
    normalize: |options, field| normal::<RadioOptions>(options, field),
}

impl ControlScript for Radio {
    fn script(&self) -> Script {
        Script::picked(
            Setup::Field(T::String),
            BOX,
            [
                Sample { acts: &[Click("[data-testid={id}-green]")], shown: "Green", stored: "\"green\"" },
                Sample { acts: &[Click("[data-testid={id}-blue]")], shown: "Blue", stored: "\"blue\"" },
                Sample { acts: &[Key("ArrowDown")], shown: "Green", stored: "\"green\"" },
            ],
            &[Click("[data-testid={id}-clear]")],
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layout_is_one_of_two() {
        let field = FieldCtx { field_type: T::String, choices: &[] };
        assert_eq!(ENTRY.normalize(&Value::Null, &field), Ok(json!({"layout": "horizontal"})));
        assert!(ENTRY.normalize(&json!({"layout": "horizontal"}), &field).is_ok());
        assert!(ENTRY.normalize(&json!({"layout": "diagonal"}), &field).is_err());
        // Issue #431: a field saved before the default became "horizontal" keeps the "vertical" it stores; only a field with
        // no layout gets the new default. Headla has no release yet, so no database holds the old default it did not choose.
        assert_eq!(ENTRY.normalize(&json!({"layout": "vertical"}), &field), Ok(json!({"layout": "vertical"})));
        assert_eq!(ENTRY.normalize(&json!({}), &field), Ok(json!({"layout": "horizontal"})));
    }
}
