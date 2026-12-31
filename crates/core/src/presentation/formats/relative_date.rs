//! The `relative-date` format: "2 days ago"; a date further away than a number of days the field sets is written as a date
//! instead (issue #249).

use crate::presentation::entry::prelude::*;

/// Relative date: after how many days the date is written as a date (none: always "… ago").
#[derive(Debug, Serialize, Deserialize, Default)]
#[serde(default, deny_unknown_fields)]
pub struct RelativeOptions {
    pub date_after_days: Option<u32>,
}

impl RelativeOptions {
    /// Is a time `distance` seconds away (before or after now) written in words ("2 days ago")? Else as a date.
    pub fn in_words(&self, distance: i64) -> bool {
        self.date_after_days
            .is_none_or(|days| distance.unsigned_abs() <= u64::from(days) * 86_400)
    }
}

/// The options of the format, described once.
const OPTIONS: &[OptionSpec] = &[option(
    "date_after_days",
    "Show the date after this many days",
    OptionKind::Int,
)
.hint("7")];

crate::presentation::entry::format_entry! {
    /// The `relative-date` format.
    RelativeDate: "relative-date", order 40,
    meta: ("Relative date", "How long ago or how far ahead, in words; the full time is in the tooltip.", "timer"),
    types: &[T::DateTime],
    rank: |_, _| None,
    normalize: |options, _| normal_with::<RelativeOptions>(options, |o| {
        o.date_after_days
            .map_or(Ok(()), |d| within("date_after_days", d, 1, 3650))
    }),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_always_in_words_unless_a_limit_is_set_and_it_is_never_the_default() {
        let field = FieldCtx { field_type: T::DateTime, choices: &[] };
        // Issue #249 added the one option: not set, every date is in words.
        assert_eq!(ENTRY.normalize(&Value::Null, &field), Ok(json!({"date_after_days": null})));
        assert_eq!(ENTRY.default_rank(T::DateTime, false), None);
        assert!(ENTRY.normalize(&json!({"date_after_days": 0}), &field).is_err());
        assert!(ENTRY.normalize(&json!({"date_after_days": 3651}), &field).is_err());
        assert!(RelativeOptions::default().in_words(400 * 86_400));
    }

    #[test]
    fn a_date_further_away_than_the_limit_is_written_as_a_date() {
        let week = RelativeOptions { date_after_days: Some(7) };
        assert!(week.in_words(7 * 86_400) && week.in_words(-7 * 86_400));
        assert!(!week.in_words(7 * 86_400 + 1) && !week.in_words(-8 * 86_400));
        assert!(!week.in_words(i64::MIN), "no overflow at the far end");
    }
}
