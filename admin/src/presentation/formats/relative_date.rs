//! The `relative-date` format (admin half): "2 days ago", the full time in the tooltip; a date further away than the days the field
//! sets is written as a date instead (issue #249).

use crate::i18n::dates::{formatted, relative, Style};
use crate::presentation::shared::cells::{date_cell, date_title};
use crate::presentation::{Cell, FormatView, Gallery};
use dioxus::prelude::*;
use headla_core::presentation::formats::relative_date::RelativeOptions;
use headla_core::presentation::FormatEnv;
use headla_core::time::epoch;
use serde_json::Value;

/// The text of a timestamp: in words while it is within the days of the options, else its date. None when it is not a timestamp.
fn text_of(iso: &str, options: &Value, env: &FormatEnv) -> Option<String> {
    let then = epoch(iso)?;
    let options: RelativeOptions = serde_json::from_value(options.clone()).unwrap_or_default();
    if options.in_words(env.now_secs().saturating_sub(then)) {
        relative(iso, env)
    } else {
        formatted(iso, Style::Date, env)
    }
}

headla_core::registry_entry! {
    /// The view of the `relative-date` format.
    RelativeDate: "relative-date"
}

impl FormatView for RelativeDate {
    fn cell(&self, c: &Cell) -> Element {
        date_cell(c, |s| text_of(s, &c.f.format_options, c.env))
    }

    fn title(&self, c: &Cell) -> String {
        date_title(c)
    }

    fn names_the_moment(&self) -> bool {
        false
    }

    fn gallery(&self) -> Gallery {
        Gallery::format("relative-date", "dateTime", serde_json::json!("2026-01-31T09:30:00+00:00"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_date_within_the_days_is_in_words_and_one_further_away_is_a_date() {
        // `fixed` is 1 January 2026, 00:00 UTC.
        let env = FormatEnv::fixed();
        let week = json!({"date_after_days": 7});
        assert_eq!(text_of("2025-12-29T00:00:00Z", &week, &env).as_deref(), Some("3 days ago"));
        assert_eq!(text_of("2025-11-01T00:00:00Z", &week, &env).as_deref(), Some("1 Nov 2025"));
        assert_eq!(text_of("2025-11-01T00:00:00Z", &json!({}), &env).as_deref(), Some("2 months ago"));
        assert_eq!(text_of("not a date", &week, &env), None);
    }
}
