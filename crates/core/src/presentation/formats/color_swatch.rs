//! The `color-swatch` format (issue #249): a colour value (`#rrggbb`) as a small swatch of that colour, with the code as the text a
//! screen reader reads and the tooltip, and written beside the swatch if the field says so.

use crate::presentation::entry::prelude::*;

/// Colour swatch: whether the code is written beside the swatch.
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct SwatchOptions {
    pub show_code: bool,
}

/// The options of the format, described once.
const OPTIONS: &[OptionSpec] = &[option(
    "show_code",
    "Show the colour code",
    OptionKind::Bool(false),
)];

crate::presentation::entry::format_entry! {
    /// The `color-swatch` format.
    ColorSwatch: "color-swatch", order 75,
    meta: ("Colour swatch", "A colour as a small swatch of it; the colour code is in the tooltip and read out by a screen reader.", "palette"),
    types: &[T::String],
    rank: |_, _| None,
    normalize: |options, _| normal_with::<SwatchOptions>(options, |_| Ok(())),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_code_is_not_written_beside_the_swatch_unless_the_field_says_so() {
        let field = FieldCtx {
            field_type: T::String,
            choices: &[],
        };
        assert_eq!(
            ENTRY.normalize(&Value::Null, &field),
            Ok(json!({"show_code": false}))
        );
        assert_eq!(
            ENTRY.normalize(&json!({"show_code": true}), &field),
            Ok(json!({"show_code": true}))
        );
        assert!(ENTRY.normalize(&json!({"show_code": "yes"}), &field).is_err());
        assert!(ENTRY.normalize(&json!({"size": 3}), &field).is_err());
        assert_eq!(ENTRY.default_rank(T::String, false), None);
    }
}
