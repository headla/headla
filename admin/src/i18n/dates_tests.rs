//! Tests of the dates the admin writes, with a fixed format environment (English, UTC, 2026-01-01).

use super::*;
use crate::i18n::env;
use headla_core::time::iso_of;

#[test]
fn time_formats_timestamps_only() {
    let env = env();
    assert_eq!(
        time("2026-11-25T09:17:59.5+00:00", &env).as_deref(),
        Some("25 Nov 2026 at 09:17 UTC"),
        "the day, \"at\", the clock without seconds (issue #341) and the zone it is read in (review of issue #109)"
    );
    assert_eq!(time("2026-11-25", &env), None);
    // Review 2 of issue #109: a phone card breaks a moment only before its clock, so the day and the clock each stay whole.
    assert_eq!(
        time_halves("2026-11-25T09:17:59.5+00:00", &env),
        Some(("25 Nov 2026 at".to_string(), "09:17 UTC".to_string()))
    );
    assert_eq!(time_halves("2026-11-25", &env), None);
    for s in [
        "",
        "hello",
        "2026-11-25T09:17:59+02:00",
        "Getting started with headless content",
    ] {
        assert_eq!(time(s, &env), None, "{s}");
    }
}

#[test]
fn the_full_time_has_iso_8601_form_with_its_offset_and_the_zone() {
    assert_eq!(
        full("2026-11-25T09:17:59+00:00").as_deref(),
        Some("2026-11-25T09:17:59Z UTC")
    );
    // Issue #1519: the exact moment keeps the fraction of a second it has (no trailing zeros), so "…59.25Z" is not shown as "…59".
    assert_eq!(
        full("2026-11-25T09:17:59.25Z").as_deref(),
        Some("2026-11-25T09:17:59.25Z UTC")
    );
    assert_eq!(
        full("2026-11-25T09:17:59.500000+00:00").as_deref(),
        Some("2026-11-25T09:17:59.5Z UTC")
    );
    assert_eq!(
        full("2026-11-25T09:17:59.000Z").as_deref(),
        Some("2026-11-25T09:17:59Z UTC")
    );
    assert_eq!(full("2026-11-25"), None);
    // Review of #109: the panel's exact time names the offset of its own instant, so the hour that happens twice in autumn is
    // two different texts (WCAG 3.2.4); UTC needs no offset after its name.
    let berlin = |east| headla_core::time::Zone {
        name: "Europe/Berlin".into(),
        east_minutes: east,
    };
    assert_eq!(
        exact_text("25 Oct 2026", "02:30:00", &berlin(120)),
        "25 Oct 2026, 02:30:00 Europe/Berlin (UTC+02:00)"
    );
    assert_eq!(
        exact_text("25 Oct 2026", "02:30:00", &berlin(60)),
        "25 Oct 2026, 02:30:00 Europe/Berlin (UTC+01:00)"
    );
    assert_eq!(
        exact_text("24 Nov 2026", "09:30:15", &headla_core::time::Zone::utc()),
        "24 Nov 2026, 09:30:15 UTC"
    );
}

#[test]
fn a_formatted_date_shows_the_date_the_time_or_both() {
    let (env, iso) = (env(), "2026-11-25T09:17:59+00:00");
    assert_eq!(
        formatted(iso, Style::Date, &env).as_deref(),
        Some("25 Nov 2026")
    );
    assert_eq!(
        formatted(iso, Style::Time, &env).as_deref(),
        Some("09:17"),
        "a time of day alone is a clock, not a moment"
    );
    assert_eq!(
        formatted(iso, Style::DateTime, &env).as_deref(),
        Some("25 Nov 2026 at 09:17 UTC"),
        "a date and a time read as a sentence, with the zone"
    );
    assert_eq!(formatted("nope", Style::Date, &env), None);
    assert_eq!(Style::from_name("time"), Style::Time);
    assert_eq!(Style::from_name("anything"), Style::DateTime);
    assert_eq!(relative("not a date", &env), None);
}

#[test]
fn a_distance_is_counted_from_the_now_of_the_environment() {
    let env = env();
    let then = |back: i64| iso_of(env.now_secs() - back);
    assert_eq!(
        relative(&then(2 * 86_400), &env).as_deref(),
        Some("2 days ago")
    );
    assert_eq!(relative(&then(-3_600), &env).as_deref(), Some("in 1 hour"));
    assert_eq!(relative(&then(5), &env).as_deref(), Some("just now"));
}

// Closest test: `a_formatted_date_shows_the_date_the_time_or_both`, which checks the English form; without the browser's `Intl` the
// date is written from the message files, so every language of the admin writes its own month names (issue #238).
#[test]
fn a_date_the_browser_cannot_write_uses_the_month_names_of_the_language() {
    let iso = "2026-11-25T09:17:59+00:00";
    let (tag, day, both) = ("ar", "25 نوفمبر 2026", "25 نوفمبر 2026 في 09:17 UTC");
    crate::i18n::set_language(tag);
    let env = env();
    assert_eq!(
        formatted(iso, Style::Date, &env).as_deref(),
        Some(day),
        "{tag}"
    );
    assert_eq!(
        formatted(iso, Style::DateTime, &env).as_deref(),
        Some(both),
        "{tag}"
    );
    crate::i18n::set_language("en");
}

// Closest test: `time_formats_timestamps_only`, which checks the moment without seconds; this one reads the exact form that keeps seconds and
// the fraction (issue #1519), so it needs its own values.
#[test]
fn an_exact_moment_keeps_its_seconds_and_its_fraction() {
    let env = env();
    let halves = |s: &str| exact_halves(s, &env, true);
    assert_eq!(
        halves("2026-12-01T10:00:00Z"),
        time_halves("2026-12-01T10:00:00Z", &env),
        "on the minute it reads as every moment"
    );
    assert_eq!(
        halves("2026-12-01T10:00:59.25Z"),
        Some(("1 Dec 2026 at".to_string(), "10:00:59.25 UTC".to_string()))
    );
    assert_eq!(
        exact_halves("2026-12-01T10:00:59.25Z", &env, false),
        Some(("1 Dec 2026 at".to_string(), "10:00:59 UTC".to_string())),
        "a table cell has the seconds; the fraction is for the details and the tooltip"
    );
    assert_eq!(
        exact_moment("2026-12-30T23:59:59Z", &env).as_deref(),
        Some("30 Dec 2026 at 23:59:59 UTC")
    );
    assert_eq!(
        exact_moment("2026-12-30T23:59:00.5Z", &env).as_deref(),
        Some("30 Dec 2026 at 23:59:00.5 UTC")
    );
    assert_eq!(exact_moment("2026-12-30", &env), None);
    // The fraction stands after the seconds by their place: minute and second equal ("23:59.5:59" was a text search for ":59"), the usual end of a day.
    assert_eq!(
        exact_moment("2026-12-30T23:59:59.5Z", &env).as_deref(),
        Some("30 Dec 2026 at 23:59:59.5 UTC")
    );
    assert_eq!(
        exact_moment("2026-12-30T05:05:05.05Z", &env).as_deref(),
        Some("30 Dec 2026 at 05:05:05.05 UTC")
    );
    // The browser can write three places at most; the three are asked for, never more.
    assert_eq!(fraction_digits("5"), "1");
    assert_eq!(fraction_digits("25"), "2");
    assert_eq!(fraction_digits("123456"), "3");
    assert_eq!(
        exact_moment("2026-12-30T10:00:01.123456Z", &env).as_deref(),
        Some("30 Dec 2026 at 10:00:01.123 UTC")
    );
    // A zone with an offset that has a colon ("UTC+06:30") is not mistaken for the clock.
    let mut yangon = env.clone();
    let (utc, wall) = (
        headla_core::time::parse_iso("2026-12-30T00:00:00Z").unwrap(),
        headla_core::time::parse_iso("2026-12-30T06:30:00Z").unwrap(),
    );
    yangon.zone = headla_core::time::Zone::at("Asia/Yangon", &utc, &wall).unwrap();
    let text = exact_moment("2026-12-30T10:30:30.5Z", &yangon).unwrap();
    assert!(text.ends_with("10:30:30.5 UTC+06:30"), "{text}");
}

// Closest test: `a_formatted_date_shows_the_date_the_time_or_both`, which reads moments; this one is a bare day of a form box, which has no time to move (issue #1519).
#[test]
fn a_calendar_day_is_written_as_every_date_is() {
    let env = env();
    assert_eq!(
        calendar_day("2027-01-04", &env).as_deref(),
        Some("4 Jan 2027")
    );
    assert_eq!(calendar_day("soon", &env), None);
}

// Closest test: `the_full_time_has_iso_8601_form_with_its_offset_and_the_zone`, about the tooltip, which always has that form (issue #1936).
#[test]
fn a_whole_moment_has_every_place_of_its_fraction() {
    let env = FormatEnv::fixed();
    let at = |fraction: &str| whole(&format!("2026-11-25T09:17:59{fraction}Z"), &env);
    assert_eq!(at("").as_deref(), Some("25 Nov 2026 at 09:17:59 UTC"));
    let three = at(".125000");
    assert_eq!(three.as_deref(), Some("25 Nov 2026 at 09:17:59.125 UTC"));
    let four = at(".1250001");
    assert_eq!(four.as_deref(), Some("2026-11-25T09:17:59.1250001Z UTC"));
    assert_eq!(whole("soon", &env), None);
}
