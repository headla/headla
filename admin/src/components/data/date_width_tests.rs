//! Tests of the width of a date column (issue #981). Closest existing test: `status_tests.rs`
//! (`the_badge_column_fits_the_longest_label_and_grows_with_it`); it measures badges, not dates in each language, so it cannot be extended.

use super::super::text_width::{CHAR_PX, CHAR_PX_WIDE};
use super::*;
use crate::i18n::{dates, env, set_language};

/// The pixels the widest date of a day needs, by the same per-letter widths a badge uses.
fn needs(text: &str) -> f64 {
    let px = if text.is_ascii() {
        CHAR_PX
    } else {
        CHAR_PX_WIDE
    };
    text.chars().count() as f64 * px
}

/// Every day of 2026 (two-digit days and the longest month names included) as the admin writes it.
fn every_date(style: Style) -> Vec<String> {
    let mut all = vec![];
    for (month, days) in (1..=12).zip([31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31]) {
        for day in 1..=days {
            let iso = format!("2026-{month:02}-{day:02}T23:59:00+00:00");
            let shown = match style {
                Style::DateTime => dates::time(&iso, &env()),
                _ => dates::formatted(&iso, style, &env()),
            };
            all.extend(shown);
        }
    }
    all
}

#[test]
fn a_date_column_is_as_wide_as_the_widest_date_of_the_language() {
    for tag in ["en", "ar"] {
        set_language(tag);
        for style in [Style::Date, Style::DateTime] {
            let widest = every_date(style)
                .iter()
                .map(|d| needs(d))
                .fold(0.0_f64, f64::max);
            let wide = date_width(style) as f64;
            assert!(wide >= widest + 24.0, "{tag} {style:?}: {wide} < {widest}");
            assert!(
                wide < widest + 60.0,
                "{tag} {style:?}: {wide} is far too wide"
            );
        }
    }
    set_language("en");
}

/// Closest test: `a_date_column_is_as_wide_as_the_widest_date_of_the_language` (its English day is narrower than the heading, so it
/// cannot see a date that got too little room). Without a browser an English day has eleven signs ("28 Dec 2026"); with them come the
/// 12 px and 16 px of padding of the cell, without the room of the heading. The browser measures the date itself (step `tokens-names`).
#[test]
fn an_english_date_has_the_room_of_its_signs_and_its_padding() {
    set_language("en");
    let own = date_room(Style::Date);
    assert!((own - (11.0 * CHAR_PX + 28.0)).abs() < 0.01, "{own}");
}

#[test]
fn a_date_with_a_time_needs_more_than_the_day_alone() {
    set_language("en");
    assert!(date_width(Style::DateTime) > date_width(Style::Date));
}

#[test]
fn a_language_with_longer_month_names_gets_a_wider_column() {
    set_language("en");
    let english = date_width(Style::Date);
    set_language("ar");
    let arabic = date_width(Style::Date);
    set_language("en");
    assert!(arabic > english, "{arabic} <= {english}");
}
