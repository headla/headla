//! Where the zone of a moment stands (issue #1361): after the whole time in every language, and never split. New file: the closest one,
//! `dates_tests.rs`, holds what a date and a time say and has no room for these.

use super::*;
use crate::i18n::env;

// Issue #1361. Closest test: `a_date_the_browser_cannot_write_uses_the_month_names_of_the_language`, which checks the whole text; it cannot be
// extended, because this one checks where each part stands: day, month, year, clock and zone in the order of the language, the zone after the
// whole time; no direction mark is written, so in a right-to-left language the zone stands left of the clock.
#[test]
fn the_zone_stands_after_the_whole_time_in_english_and_arabic() {
    let iso = "2026-11-25T09:17:59+00:00";
    for (tag, order) in [
        ("en", vec!["25", "Nov", "2026", "at", "09:17", "UTC"]),
        ("ar", vec!["25", "نوفمبر", "2026", "في", "09:17", "UTC"]),
    ] {
        crate::i18n::set_language(tag);
        let env = env();
        let text = time(iso, &env).unwrap();
        let at: Vec<usize> = order
            .iter()
            .map(|p| text.find(p).unwrap_or(usize::MAX))
            .collect();
        assert!(
            at.windows(2).all(|w| w[0] < w[1]),
            "{tag}: {text:?} must hold {order:?} in this order"
        );
        assert!(
            text.ends_with("UTC"),
            "{tag}: the zone ends the text: {text:?}"
        );
        let (first, second) = time_halves(iso, &env).unwrap();
        assert!(
            second.starts_with("09:17") && second.ends_with("UTC"),
            "{tag}: the clock half holds the clock and the zone: {second:?}"
        );
        assert!(
            first.starts_with("25") && !first.contains("UTC"),
            "{tag}: the day half holds the day: {first:?}"
        );
    }
    crate::i18n::set_language("en");
    assert!(
        !time(iso, &env()).unwrap().contains('\u{200E}'),
        "no direction mark in any language: the zone stands after the clock as plain text"
    );
    crate::i18n::set_language("ar");
    assert!(!time(iso, &env()).unwrap().contains('\u{200E}'));
    crate::i18n::set_language("en");
}

// Issue #1361, review 1. Closest test: `the_zone_stands_after_the_whole_time_in_english_and_arabic`, which checks `time`; it cannot be
// extended, because the activity tooltip and panel write their moment through `exact_text`, which must join the zone the same way.
#[test]
fn the_exact_time_has_its_zone_after_the_clock_in_arabic() {
    let berlin = headla_core::time::Zone {
        name: "Europe/Berlin".into(),
        east_minutes: 60,
    };
    for (tag, day, clock, zone, want) in [
        (
            "ar",
            "25 نوفمبر 2026",
            "09:17:05",
            headla_core::time::Zone::utc(),
            "25 نوفمبر 2026، 09:17:05 UTC",
        ),
        (
            "ar",
            "25 نوفمبر 2026",
            "09:17:05",
            berlin,
            "25 نوفمبر 2026، 09:17:05 Europe/Berlin (UTC+01:00)",
        ),
    ] {
        crate::i18n::set_language(tag);
        let text = exact_text(day, clock, &zone);
        crate::i18n::set_language("en");
        assert_eq!(text, want);
        assert!(!text.contains('\u{200E}'), "{text:?}");
        assert!(
            text.find(clock) < text.rfind(&zone.name),
            "the zone is after the clock: {text:?}"
        );
    }
}

// Issue #1361, round 3. Closest test: `the_zone_stands_after_the_whole_time_in_english_and_arabic`, whose clock never equals the
// digits of the zone; it cannot be extended, because it needs a zone whose offset repeats the clock (Adelaide 10:30, Chatham 12:45).
#[test]
fn a_zone_with_the_digits_of_the_clock_is_not_split() {
    for (iso, east, clock, zone) in [
        ("2026-11-25T10:30:00+00:00", 630, "10:30", "UTC+10:30"),
        ("2026-11-25T12:45:00+00:00", 765, "12:45", "UTC+12:45"),
    ] {
        let mut env = env();
        env.zone = headla_core::time::Zone {
            name: "Test/Zone".into(),
            east_minutes: east,
        };
        let (first, second) = time_halves(iso, &env).unwrap();
        assert_eq!(second, format!("{clock} {zone}"), "{first:?}");
        assert_eq!(first, "25 Nov 2026 at");
        // The exact form, which has seconds, joins its zone the same way.
        let exact = exact_halves(&iso.replace(":00+", ":30.5+"), &env, true);
        let want = (first, format!("{clock}:30.5 {zone}"));
        assert_eq!(exact, Some(want));
    }
}
