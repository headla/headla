//! The `badge` format: a badge with a colour per value, and an icon, so colour is never the only sign.

use crate::presentation::entry::prelude::*;
use std::collections::BTreeMap;

/// Badge: a colour per value.
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct BadgeOptions {
    pub colors: BTreeMap<String, String>,
}

/// The options of the format, described once.
const OPTIONS: &[OptionSpec] = &[
        option("colors", "Colour of each value", OptionKind::Colors),
    ];

crate::presentation::entry::format_entry! {
    /// The `badge` format.
    Badge: "badge", order 20,
    meta: ("Badge", "A badge with the words, an icon and a colour for each value.", "badge"),
    types: &[T::String, T::Json],
    rank: |field_type, has_choices| (field_type == T::String && has_choices).then_some(2),
    normalize: |options, field| normal_with::<BadgeOptions>(options, |o| check_colors(&o.colors, field.choices)),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_are_palette_names_for_choices_that_exist() {
        let choices = vec!["a".to_string()];
        let field = FieldCtx { field_type: T::String, choices: &choices };
        let ok = json!({"colors": {"a": "violet"}});
        assert_eq!(ENTRY.normalize(&ok, &field), Ok(ok.clone()));
        let hex = json!({"colors": {"a": "#ff0000"}});
        assert!(ENTRY.normalize(&hex, &field).is_err(), "a hex code is not a palette colour");
    }
}
