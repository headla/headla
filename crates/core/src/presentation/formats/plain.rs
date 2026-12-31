//! The `plain` format: the value as it is; a long text may be cut short after a number of characters (issue #249), the whole text
//! in the tooltip.

use crate::presentation::entry::prelude::*;

/// Plain: where a text is cut short (none: never).
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct PlainOptions {
    pub max_length: Option<u32>,
}

/// The options of the format, described once.
const OPTIONS: &[OptionSpec] = &[option("max_length", "Cut text after", OptionKind::Int).hint("in characters")];

crate::presentation::entry::format_entry! {
    /// The `plain` format.
    Plain: "plain", order 10,
    meta: ("Plain", "The value as it is; numbers in the number font, JSON in the code font.", "baseline"),
    types: &[T::String, T::Text, T::Integer, T::Float, T::Boolean, T::DateTime, T::Json, T::Uuid, T::M2o],
    rank: |_, _| Some(0),
    normalize: |options, _| normal_with::<PlainOptions>(options, |o| {
        o.max_length.map_or(Ok(()), |n| within("max_length", n, 4, 2000))
    }),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_cut_can_be_set_and_every_type_fits() {
        let field = FieldCtx { field_type: T::String, choices: &[] };
        // Issue #249 added the one option: not set, the text is never cut.
        assert_eq!(ENTRY.normalize(&Value::Null, &field), Ok(json!({"max_length": null})));
        assert!(ENTRY.normalize(&json!({"x": 1}), &field).is_err());
        assert_eq!(ENTRY.normalize(&json!({"max_length": 40}), &field), Ok(json!({"max_length": 40})));
        assert!(ENTRY.normalize(&json!({"max_length": 3}), &field).is_err());
        assert!(ENTRY.normalize(&json!({"max_length": 2001}), &field).is_err());
        assert_eq!(ENTRY.types().len(), 9);
    }
}
