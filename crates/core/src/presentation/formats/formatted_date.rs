//! The `formatted-date` format: a date, a time or both, in the reader's language.

use crate::presentation::entry::prelude::*;

const STYLES: &[&str] = &["date", "time", "datetime"];

/// What a formatted date shows.
#[derive(Debug, Serialize, Deserialize, Default, Clone, Copy, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum DateStyle {
    Date,
    Time,
    #[default]
    DateTime,
}

/// Formatted date: the style.
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct DateFormatOptions {
    pub style: DateStyle,
}

/// The options of the format, described once.
const OPTIONS: &[OptionSpec] = &[
        option("style", "Shows", OptionKind::Pick(STYLES)),
    ];

crate::presentation::entry::format_entry! {
    /// The `formatted-date` format.
    FormattedDate: "formatted-date", order 50,
    meta: ("Formatted date", "The date, the time or both, in the reader's language and time zone.", "calendar-days"),
    types: &[T::DateTime],
    rank: |field_type, _| (field_type == T::DateTime).then_some(1),
    normalize: |options, _| normal_with::<DateFormatOptions>(options, |_| Ok(())),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_style_is_one_of_three() {
        let field = FieldCtx { field_type: T::DateTime, choices: &[] };
        assert_eq!(ENTRY.normalize(&Value::Null, &field), Ok(json!({"style": "datetime"})));
        assert!(ENTRY.normalize(&json!({"style": "week"}), &field).is_err());
    }
}
