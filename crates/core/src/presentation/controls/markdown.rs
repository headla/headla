//! The `markdown` control: Markdown with a live preview.

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Script, Setup, Typed, BOX};

/// Markdown, with the rendered text behind a Preview tab.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct MarkdownOptions {
    pub placeholder: String,
    pub rows: u32,
    pub max_length: Option<u32>,
    pub preview: bool,
}

impl Check for MarkdownOptions {
    fn check(&self, _: &FieldCtx) -> Result<(), String> {
        check_text(&self.placeholder, Some(self.rows), self.max_length, 1_000_000)
    }
}

impl Default for MarkdownOptions {
    fn default() -> Self {
        MarkdownOptions { preview: true, placeholder: String::new(), rows: 8, max_length: None }
    }
}

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[
    PLACEHOLDER,
    ROWS,
    MAX_LENGTH,
    option("preview", "Live preview", OptionKind::Bool(true)),
];

crate::presentation::entry::control_entry! {
    /// The `markdown` control.
    Markdown: "markdown", order 30,
    meta: ("Formatted text", "Text formatted with simple signs (Markdown), with Write and Preview tabs.", "file-text"),
    types: &[T::Text, T::String],
    rank: |_, _| None,
    place: Main,
    normalize: |options, field| normal::<MarkdownOptions>(options, field),
    check: text_value,
}

impl ControlScript for Markdown {
    fn script(&self) -> Script {
        Script::typed(
            Setup::Field(T::Text),
            BOX,
            Typed(&[Type("**Check** one")], "**Check** one", "\"**Check** one\""),
            Typed(&[Type("Retyped")], "Retyped", "\"Retyped\""),
        )
        .skip(&[("invalid", "any text is Markdown, shown as it is written")])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn options_are_stored_complete() {
        let field = FieldCtx { field_type: T::Text, choices: &[] };
        assert_eq!(
            ENTRY.normalize(&json!({"rows": 12}), &field),
            Ok(json!({"placeholder": "", "rows": 12, "max_length": null, "preview": true}))
        );
    }
}
