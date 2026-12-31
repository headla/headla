//! The `color` control: a colour, `#rrggbb`.

use crate::items::told;
use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Script, Setup, Typed};
use crate::presentation::palette::is_hex_color;

/// The most shortcuts to colours.
pub const MAX_PRESETS: usize = 24;

/// A colour: shortcuts to colours people use often.
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct ColorOptions {
    pub presets: Vec<String>,
}

impl Check for ColorOptions {
    fn check(&self, _: &FieldCtx) -> Result<(), String> {
        if self.presets.len() > MAX_PRESETS {
            return Err(format!("At most {MAX_PRESETS} presets."));
        }
        match self.presets.iter().find(|p| !is_hex_color(p)) {
            Some(bad) => Err(format!("\"{}\" is not a colour written #rrggbb.", told(bad))),
            None => Ok(()),
        }
    }
}

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[
        option("presets", "Colours to choose from", OptionKind::List).hint("#0e9f8e, #ff6347"),
    ];

crate::presentation::entry::control_entry! {
    /// The `color` control.
    Color: "color", order 120,
    meta: ("Colour", "A colour, stored as #rrggbb.", "palette"),
    types: &[T::String],
    rank: |_, _| None,
    normalize: |options, field| normal::<ColorOptions>(options, field),
    check: |value, _, _, _| {
        if !value.as_str().is_some_and(is_hex_color) {
            return Err("must be a colour written #rrggbb".to_string());
        }
        Ok(value)
    },
}

impl ControlScript for Color {
    fn script(&self) -> Script {
        Script::typed(
            Setup::Field(T::String),
            "[data-testid={id}-text]",
            Typed(&[Type("tomato")], "#ff6347", "\"#ff6347\""),
            Typed(&[Type("#0fa")], "#00ffaa", "\"#00ffaa\""),
        )
        .invalid(&["#12"])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presets_and_values_are_written_rrggbb() {
        let field = FieldCtx { field_type: T::String, choices: &[] };
        assert!(ENTRY.normalize(&json!({"presets": ["red"]}), &field).unwrap_err().contains("#rrggbb"));
        assert!(ENTRY.normalize(&json!({"presets": ["#0e9f8e"]}), &field).is_ok());
        let env = CleanEnv::default();
        assert!(ENTRY.check_value(json!("#0e9f8e"), &Value::Null, &field, &env).is_ok());
        assert!(ENTRY.check_value(json!("red"), &Value::Null, &field, &env).is_err());
        // The example is written as the editor writes every colour, in small letters (issue #249).
        assert_eq!(OPTIONS[0].hint, OPTIONS[0].hint.to_lowercase());
    }
}
