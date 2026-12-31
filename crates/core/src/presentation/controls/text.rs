//! The `text` control: one line of text.

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Script, Setup, Typed, BOX};

/// One line of text.
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct TextOptions {
    pub placeholder: String,
    pub max_length: Option<u32>,
}

impl Check for TextOptions {
    fn check(&self, _: &FieldCtx) -> Result<(), String> {
        check_text(&self.placeholder, None, self.max_length, 100_000)
    }
}

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[PLACEHOLDER, MAX_LENGTH];

crate::presentation::entry::control_entry! {
    /// The `text` control.
    Text: "text", order 10,
    meta: ("Text", "One line of text.", "type"),
    types: &[T::String, T::Uuid],
    rank: |field_type, _| matches!(field_type, T::String | T::Uuid).then_some(1),
    place: Main,
    normalize: |options, field| normal::<TextOptions>(options, field),
    check: text_value,
}

impl ControlScript for Text {
    fn script(&self) -> Script {
        Script::typed(
            Setup::Field(T::String),
            BOX,
            Typed(&[Type("Check one")], "Check one", "\"Check one\""),
            Typed(&[Type("Retyped")], "Retyped", "\"Retyped\""),
        )
        .skip(&[("invalid", "any text is a value of a text field")])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_filled_in_and_the_length_is_checked() {
        let field = FieldCtx { field_type: T::String, choices: &[] };
        assert_eq!(
            ENTRY.normalize(&Value::Null, &field),
            Ok(json!({"placeholder": "", "max_length": null}))
        );
        assert!(ENTRY.normalize(&json!({"max_length": 0}), &field).is_err());
        let opts = json!({"max_length": 3});
        let env = CleanEnv::default();
        assert!(ENTRY.check_value(json!("abc"), &opts, &field, &env).is_ok());
        assert!(ENTRY.check_value(json!("abcd"), &opts, &field, &env).is_err());
    }
}
