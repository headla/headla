//! The `rich-text` control: formatted text, stored as sanitised HTML.

use crate::presentation::entry::prelude::*;
use crate::presentation::script::{Act::*, ControlScript, Script, Setup, Typed};
use serde_json::json;

/// Rich text.
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct RichTextOptions {
    pub placeholder: String,
}

impl Check for RichTextOptions {
    fn check(&self, _: &FieldCtx) -> Result<(), String> {
        short("placeholder", &self.placeholder, MAX_PLACEHOLDER_LEN)
    }
}

/// The options of the control, described once.
const OPTIONS: &[OptionSpec] = &[PLACEHOLDER];

crate::presentation::entry::control_entry! {
    /// The `rich-text` control.
    RichText: "rich-text", order 40,
    meta: ("Rich text", "Formatted text; the HTML is sanitised before it is stored.", "text-cursor-input"),
    types: &[T::Text, T::String],
    rank: |_, _| None,
    place: Main,
    normalize: |options, field| normal::<RichTextOptions>(options, field),
    check: |value, _, _, env| Ok(json!((env.sanitize_html)(value.as_str().unwrap_or_default()))),
}

impl ControlScript for RichText {
    fn script(&self) -> Script {
        Script::typed(
            Setup::Field(T::Text),
            "[data-testid={id}-area]",
            Typed(&[Type("Check one")], "Check one", "\"*Check one*\""),
            Typed(&[Type("Retyped")], "Retyped", "\"*Retyped*\""),
        )
        .skip(&[("invalid", "any text is rich text")])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_value_is_sanitised_with_the_sanitiser_that_is_passed_in() {
        let field = FieldCtx { field_type: T::Text, choices: &[] };
        let dirty = json!("<p onclick=\"x()\">Hi</p><script>bad()</script>");
        let out = ENTRY.check_value(dirty.clone(), &Value::Null, &field, &CleanEnv::default());
        assert_eq!(out, Ok(json!("<p>Hi</p>")));
        let upper = CleanEnv { sanitize_html: |s| s.to_uppercase() };
        assert_eq!(ENTRY.check_value(json!("ab"), &Value::Null, &field, &upper), Ok(json!("AB")));
    }
}
