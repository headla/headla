//! The `code` control: text in a monospace editor, or JSON.

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Script, Setup, Typed};

/// The languages a code editor knows (they decide the checks, not the colours: there is no highlighter).
pub const LANGUAGES: [&str; 8] = [
    "plain",
    "json",
    "html",
    "css",
    "javascript",
    "sql",
    "yaml",
    "markdown",
];

/// A code or JSON editor.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct CodeOptions {
    pub language: String,
    pub line_numbers: bool,
    pub rows: u32,
}

impl Default for CodeOptions {
    fn default() -> Self {
        CodeOptions {
            language: "plain".into(),
            line_numbers: true,
            rows: 10,
        }
    }
}

impl Check for CodeOptions {
    fn check(&self, _: &FieldCtx) -> Result<(), String> {
        if !LANGUAGES.contains(&self.language.as_str()) {
            return Err(format!("language is one of: {}.", LANGUAGES.join(", ")));
        }
        within("rows", self.rows, 2, 60)
    }
}

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[
        option("language", "Language", OptionKind::Pick(&LANGUAGES)),
        option("line_numbers", "Line numbers", OptionKind::Bool(true)),
        ROWS,
    ];

/// A value of a code field: JSON text that has to parse when the language is JSON and the field is not a JSON field.
fn check_code(value: Value, options: &Value, field: &FieldCtx) -> Result<Value, String> {
    if options["language"] == "json" && field.field_type != T::Json {
        let text = value.as_str().unwrap_or("");
        serde_json::from_str::<Value>(text).map_err(|e| format!("must be valid JSON: {e}"))?;
    }
    Ok(value)
}

crate::presentation::entry::control_entry! {
    /// The `code` control.
    Code: "code", order 180,
    meta: ("Code or JSON", "Text in a monospace editor; JSON is checked as it is written.", "code"),
    types: &[T::Json, T::Text, T::String],
    rank: |field_type, _| (field_type == T::Json).then_some(1),
    place: Main,
    normalize: |options, field| normal::<CodeOptions>(options, field),
    check: |value, options, field, _| check_code(value, options, field),
}

impl ControlScript for Code {
    fn script(&self) -> Script {
        Script::typed(
            Setup::Field(T::Json),
            "[data-testid={id}-area]",
            Typed(&[Type("[1, 2]")], "[1, 2]|[ 1, 2 ]", "[1, 2]"),
            Typed(&[Type("{\"a\": 1}")], "{\"a\": 1}", "{\"a\": 1}"),
        )
        .invalid(&["[1, "])
        .options("{\"language\": \"json\"}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_text_has_to_parse_and_the_language_is_known() {
        let text = FieldCtx { field_type: T::Text, choices: &[] };
        let opts = ENTRY.normalize(&json!({"language": "json"}), &text).unwrap_or_default();
        let env = CleanEnv::default();
        assert!(ENTRY.check_value(json!("{\"a\": 1}"), &opts, &text, &env).is_ok());
        assert!(ENTRY.check_value(json!("{oops"), &opts, &text, &env).unwrap_err().contains("JSON"));
        let json_field = FieldCtx { field_type: T::Json, choices: &[] };
        assert_eq!(
            ENTRY.check_value(json!({"any": [1]}), &Value::Null, &json_field, &env),
            Ok(json!({"any": [1]}))
        );
        assert!(ENTRY.normalize(&json!({"language": "cobol"}), &text).unwrap_err().contains("language"));
    }
}
