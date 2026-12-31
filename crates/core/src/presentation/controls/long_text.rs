//! The `long-text` control: several lines of text.

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Script, Setup, Typed, BOX};

/// Several lines of text.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct LongTextOptions {
    pub placeholder: String,
    pub rows: u32,
    pub max_length: Option<u32>,
}

impl Default for LongTextOptions {
    fn default() -> Self {
        LongTextOptions { placeholder: String::new(), rows: 6, max_length: None }
    }
}

impl Check for LongTextOptions {
    fn check(&self, _: &FieldCtx) -> Result<(), String> {
        check_text(&self.placeholder, Some(self.rows), self.max_length, 1_000_000)
    }
}

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[PLACEHOLDER, ROWS, MAX_LENGTH];

crate::presentation::entry::control_entry! {
    /// The `long-text` control.
    LongText: "long-text", order 20,
    meta: ("Long text", "Several lines of text.", "text-align-start"),
    types: &[T::Text, T::String],
    rank: |field_type, _| (field_type == T::Text).then_some(1),
    place: Main,
    normalize: |options, field| normal::<LongTextOptions>(options, field),
    check: text_value,
}

impl ControlScript for LongText {
    fn script(&self) -> Script {
        Script::typed(
            Setup::Field(T::Text),
            BOX,
            Typed(&[Type("Check one")], "Check one", "\"Check one\""),
            Typed(&[Type("Retyped")], "Retyped", "\"Retyped\""),
        )
        .skip(&[("invalid", "any text is a value of a long text field")])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_are_filled_in_and_the_lines_are_checked() {
        let field = FieldCtx { field_type: T::Text, choices: &[] };
        assert_eq!(
            ENTRY.normalize(&Value::Null, &field),
            Ok(json!({"placeholder": "", "rows": 6, "max_length": null}))
        );
        assert!(ENTRY.normalize(&json!({"rows": 1}), &field).unwrap_err().contains("rows is between 2 and 40"));
    }
}
