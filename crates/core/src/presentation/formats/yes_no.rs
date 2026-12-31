//! The `yes-no` format: "Yes" and "No" (or your words), as a badge of words, an icon or a switch (issue #249); the icon and the
//! switch carry the words as the text a screen reader reads and the tooltip.

use crate::presentation::entry::prelude::*;

/// How a yes or a no looks.
const DISPLAYS: &[&str] = &["words", "icon", "switch"];

/// How a yes or a no looks: the words in a badge, a tick or a cross, or a switch that is on or off.
#[derive(Debug, Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Display {
    #[default]
    Words,
    Icon,
    Switch,
}

/// Yes / no: the words and how they look.
#[derive(Debug, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct YesNoOptions {
    pub yes: String,
    pub no: String,
    pub display: Display,
}

impl Default for YesNoOptions {
    fn default() -> Self {
        YesNoOptions {
            yes: "Yes".into(),
            no: "No".into(),
            display: Display::Words,
        }
    }
}

/// The options of the format, described once.
const OPTIONS: &[OptionSpec] = &[
        option("display", "Shown as", OptionKind::Pick(DISPLAYS))
            .note("With an icon or a switch, the words are read aloud and shown on hover."),
        option("yes", "Words for yes in tables", OptionKind::Text),
        option("no", "Words for no in tables", OptionKind::Text),
    ];

crate::presentation::entry::format_entry! {
    /// The `yes-no` format.
    YesNo: "yes-no", order 30,
    meta: ("Yes or no", "\"Yes\" and \"No\", or the words you choose.", "check"),
    types: &[T::Boolean],
    rank: |field_type, _| (field_type == T::Boolean).then_some(1),
    normalize: |options, _| normal_with::<YesNoOptions>(options, |o| {
        if [&o.yes, &o.no].iter().any(|words| words.chars().count() > MAX_YES_NO_LEN) {
            return Err(format!("yes and no are at most {MAX_YES_NO_LEN} characters."));
        }
        if o.yes.trim().is_empty() || o.no.trim().is_empty() {
            return Err("yes and no are not empty.".into());
        }
        Ok(())
    }),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_words_are_checked() {
        let field = FieldCtx { field_type: T::Boolean, choices: &[] };
        assert_eq!(
            ENTRY.normalize(&Value::Null, &field),
            Ok(json!({"yes": "Yes", "no": "No", "display": "words"}))
        );
        assert!(ENTRY.normalize(&json!({"yes": "Ja", "no": "Nein"}), &field).is_ok());
        assert!(ENTRY.normalize(&json!({"yes": " "}), &field).is_err());
        assert!(ENTRY.normalize(&json!({"no": "x".repeat(41)}), &field).is_err());
    }

    #[test]
    fn a_yes_or_a_no_is_shown_as_words_an_icon_or_a_switch() {
        let field = FieldCtx { field_type: T::Boolean, choices: &[] };
        for shown in DISPLAYS {
            let normal = ENTRY.normalize(&json!({"display": shown}), &field);
            assert_eq!(normal.map(|v| v["display"].clone()), Ok(json!(shown)), "{shown}");
        }
        assert!(ENTRY.normalize(&json!({"display": "emoji"}), &field).is_err());
        // How it looks comes first, and says what the words are for when they are not shown (issue #249).
        assert_eq!(OPTIONS[0].key, "display");
        assert!(OPTIONS[0].note.contains("read aloud"));
        assert_eq!(ENTRY.meta().label, "Yes or no", "the name the Type column gives the type");
    }
}
