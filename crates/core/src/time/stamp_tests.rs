//! Tests of reading and writing a moment: timestamps from the database and the API, the English form, the
//! offsets, seconds since 1970, RFC 3339 with microseconds and a distance in words.

use super::*;

#[test]
fn database_and_api_timestamps_are_read() {
    let want = Some(Stamp {
        year: 2026,
        month: 11,
        day: 25,
        hour: 9,
        minute: 17,
        second: 59,
    });
    assert_eq!(parse_iso("2026-11-25T09:17:59.123456+00:00"), want);
    assert_eq!(parse_iso("2026-11-25T09:17:59.123Z"), want);
    assert_eq!(parse_iso("2026-11-25T09:17:59Z"), want);
    assert_eq!(parse_iso("2026-11-25 09:17:59+00"), want);
}

#[test]
fn other_text_is_not_a_timestamp() {
    for s in [
        "",
        "hello",
        "2026-11-25",
        "2026-11-25T09:17:59",
        "2026-11-25T09:17:59+02:00",
        "2026-13-25T09:17:59Z",
        "2026-11-25T25:17:59Z",
        "2026-11-25T09:61:59Z",
        "26-11-25T09:17:59Z",
        "Getting started with headless content",
    ] {
        assert_eq!(parse_iso(s), None, "{s}");
    }
}

#[test]
fn the_english_form_reads_day_month_year_and_the_clock() {
    let t = parse_iso("2026-11-05T09:07:03Z").map(|t| english(&t));
    assert_eq!(t.as_deref(), Some("5 Nov 2026, 09:07:03"));
    let jan = parse_iso("2027-01-31T23:59:59Z").map(|t| english(&t));
    assert_eq!(jan.as_deref(), Some("31 Jan 2027, 23:59:59"));
    let at = parse_iso("2026-11-25T09:17:59Z").unwrap();
    assert_eq!(at.english_day(), "25 Nov 2026");
    assert_eq!(at.english_clock(), "09:17");
}

#[test]
fn the_full_time_has_iso_8601_form_with_its_offset() {
    let t = parse_iso("2026-11-25T09:17:59Z").unwrap();
    assert_eq!(iso_with_offset(&t, 0), "2026-11-25T09:17:59Z");
    assert_eq!(iso_with_offset(&t, 60), "2026-11-25T09:17:59+01:00");
    assert_eq!(iso_with_offset(&t, -210), "2026-11-25T09:17:59-03:30");
}

#[test]
fn offsets_are_written_with_a_sign_and_two_digit_parts() {
    assert_eq!(offset_text(390), "+06:30");
    assert_eq!(offset_text(-480), "-08:00");
    assert_eq!(offset_text(0), "+00:00");
}

#[test]
fn a_timestamp_is_read_as_seconds_since_1970() {
    assert_eq!(epoch("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(epoch("2023-11-14T22:13:20+00:00"), Some(1_700_000_000));
    assert_eq!(epoch("2026-09-02T09:00:00+00:00"), Some(1_788_339_600));
    assert_eq!(epoch("2026-09-02T09:00:00+02:00"), None, "only UTC is read");
    assert_eq!(epoch("soon"), None);
}

#[test]
fn seconds_since_1970_are_written_as_an_iso_timestamp_and_read_back() {
    assert_eq!(iso_of(0), "1970-01-01T00:00:00+00:00");
    assert_eq!(iso_of(1_700_000_000), "2023-11-14T22:13:20+00:00");
    assert_eq!(epoch(&iso_of(1_788_339_600)), Some(1_788_339_600));
    assert_eq!(
        Some(stamp_of(1_788_339_600)),
        parse_iso(&iso_of(1_788_339_600))
    );
    assert_eq!(epoch_of(&stamp_of(-1)), Some(-1));
}

#[test]
fn a_time_is_written_as_utc_with_microseconds() {
    assert_eq!(rfc3339(0), "1970-01-01T00:00:00.000000Z");
    assert_eq!(
        rfc3339(1_700_000_000_123_456),
        "2023-11-14T22:13:20.123456Z"
    );
    assert_eq!(
        rfc3339(951_782_400_000_000),
        "2000-02-29T00:00:00.000000Z",
        "a leap day"
    );
    assert_eq!(
        rfc3339(4_102_444_799_999_999),
        "2099-12-31T23:59:59.999999Z"
    );
}

#[test]
fn a_distance_is_said_in_the_biggest_unit_that_fits() {
    let now = 1_700_000_000;
    let say = |back: i64| ago(now, now - back);
    assert_eq!(say(10), "just now");
    assert_eq!(say(60), "1 minute ago");
    assert_eq!(say(5 * 60), "5 minutes ago");
    assert_eq!(say(3_600), "1 hour ago");
    assert_eq!(say(5 * 3_600), "5 hours ago");
    assert_eq!(say(86_400), "1 day ago");
    assert_eq!(say(2 * 86_400), "2 days ago");
    assert_eq!(say(45 * 86_400), "1 month ago");
    assert_eq!(say(90 * 86_400), "3 months ago");
    assert_eq!(say(400 * 86_400), "1 year ago");
    assert_eq!(say(800 * 86_400), "2 years ago");
    assert_eq!(ago(now, now + 3 * 86_400), "in 3 days");
    assert_eq!(ago(now, now + 5), "just now");
}

// Closest test: `other_text_is_not_a_timestamp` above, about `parse_iso`, which reads moments in UTC only.
#[test]
fn a_date_is_read_to_its_end() {
    for s in [
        "2026-01-31",
        "2024-02-29",
        "0001-01-01",
        "2026-01-31T09:30",
        "2026-01-31 09:30:00",
        "2026-01-31t23:59:60z",
        "2026-01-31T00:00:00.1Z",
        "2026-01-31T09:30:00.123456789+06:30",
        "2026-01-31T09:30-0800",
        "2026-01-31 09:30:00+00",
        "2026-01-31T09:30:00-15:59",
    ] {
        assert!(is_date(s), "{s}");
    }
    for s in [
        "",
        "soon",
        "2026",
        "2026-01",
        "2026-1-31",
        "2026-+1-31",
        "2026-13-45",
        "2026-02-30",
        "0000-01-01",
        "2026-01-31 garbage",
        "2026-01-31T",
        "2026-01-31 ",
        "2026-01-31Z",
        "2026-01-31-01",
        "2026-01-31T09",
        "2026-01-31T0930",
        "2026-01-31T24:00",
        "2026-01-31T09:60",
        "2026-01-31T24:00:00",
        "2026-01-31T09:60:00",
        "2026-01-31T09:30:61",
        "2026-01-31T09:30:61.5",
        "2026-01-31T09:30.5",
        "2026-01-31T09:30:00.",
        "2026-01-31T09:30:00.12345x",
        "2026-01-31T09:30:00.1234567890",
        "2026-01-31T09:30:00:00",
        "2026-01-31T09:30:00ZZ",
        "2026-01-31T09:30:00Z garbage",
        "2026-01-31T09:30:00+16:00",
        "2026-01-31T09:30:00+05:60",
        "2026-01-31T09:30:00+05:",
        "2026-01-31T09:30:00+5",
        "2026-01-31T09:30:00+053",
        "2026-01-31T09:30:00+a\u{e9}b",
        "2026-01-31T09:30:00+",
    ] {
        assert!(!is_date(s), "{s}");
    }
}
