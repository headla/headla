//! Tests of reading an exact moment with its offset and writing it in UTC. New file: the closest tests, in `stamp_tests.rs`, read UTC
//! stamps only and hold that another offset is refused.

use super::*;

/// What `text` is in UTC, or "refused".
fn read(text: &str) -> String {
    parse_rfc3339(text).map_or_else(|| "refused".into(), utc_text)
}

#[test]
fn a_moment_is_read_with_its_offset_and_written_in_utc() {
    for (text, utc) in [
        ("1970-01-01T00:00:00Z", "1970-01-01T00:00:00Z"),
        ("2027-12-31T23:59:59+06:30", "2027-12-31T17:29:59Z"),
        ("2027-12-31T23:59:59-05:00", "2028-01-01T04:59:59Z"),
        ("2027-12-31T23:59:59-00:00", "2027-12-31T23:59:59Z"),
        ("2027-12-31T23:59:59+23:59", "2027-12-31T00:00:59Z"),
        ("2027-12-31t23:59:59z", "2027-12-31T23:59:59Z"),
        ("2027-12-31T23:59:59.25Z", "2027-12-31T23:59:59.25Z"),
        ("2027-12-31T23:59:59.000001Z", "2027-12-31T23:59:59.000001Z"),
        ("2027-12-31T23:59:50.0Z", "2027-12-31T23:59:50Z"),
        (
            "2027-12-31T23:59:59.1234569Z",
            "2027-12-31T23:59:59.123456Z",
        ),
        ("1969-12-31T23:59:59.5Z", "1969-12-31T23:59:59.5Z"),
        ("9999-12-31T23:59:59Z", "9999-12-31T23:59:59Z"),
        ("0001-01-01T00:00:00Z", "0001-01-01T00:00:00Z"),
    ] {
        assert_eq!(read(text), utc, "{text}");
    }
    assert_eq!(parse_rfc3339("1970-01-01T00:00:01.5Z"), Some(1_500_000));
    assert_eq!(
        parse_rfc3339("1970-01-01T00:00:00+01:30"),
        Some(-5_400_000_000)
    );
}

// Closest test: the one above, about RFC 3339 alone; a field also takes a day, a space for the T and a time without seconds or zone (issue #1936).
#[test]
fn a_date_in_any_form_that_a_field_takes_is_written_in_utc() {
    for (text, utc) in [
        ("2026-01-31", "2026-01-31T00:00:00Z"),
        ("2026-01-31T09:30", "2026-01-31T09:30:00Z"),
        ("2026-01-31 09:30:15.5", "2026-01-31T09:30:15.5Z"),
        ("2026-01-31t09:30z", "2026-01-31T09:30:00Z"),
        ("2026-01-31T09:30:00+06:30", "2026-01-31T03:00:00Z"),
        ("2026-01-31T09:30-0800", "2026-01-31T17:30:00Z"),
        ("2026-01-31T09:30+05", "2026-01-31T04:30:00Z"),
        // A leap second is the first second of the next minute.
        ("2026-12-31T23:59:60Z", "2027-01-01T00:00:00Z"),
        ("2026-12-31T23:59:60.25+01:00", "2026-12-31T23:00:00.25Z"),
    ] {
        assert_eq!(utc_of(text).as_deref(), Some(utc), "{text}");
    }
    for text in [
        "",
        "soon",
        "2026-02-30",
        "2026-01-31T09",
        "0001-01-01T00:00+01:00",
        "9999-12-31T23:59:60Z",
    ] {
        assert_eq!(utc_of(text), None, "{text}");
    }
}

#[test]
fn text_that_names_no_exact_moment_is_refused() {
    for text in [
        "",
        "Z",
        "soon",
        "2027-12-31",
        "2027-12-31T23:59:59",
        "2027-12-31T23:59Z",
        "2027-12-31T23:59:59:00Z",
        "2027-12-31 23:59:59Z",
        "2027-12-31T23:59:60Z",
        "2027-02-30T10:00:00Z",
        "2027-12-31T23:59:59.Z",
        "2027-12-31T23:59:59.5xZ",
        "2027-12-31T23:59:59.-5Z",
        "2027-12-31T23:59:59+24:00",
        "2027-12-31T23:59:59+05:60",
        "2027-12-31T23:59:59+0630",
        "2027-12-31T23:59:59 06:30",
        "2027-12-31T23:59:59*06:30",
        "2027-12-31T23:59:59+6:300",
        "2027-12-31T23:59:59\u{20ac}6:30",
        "+06:30",
        "9999-12-31T23:59:59-00:01",
        "0001-01-01T00:00:00+00:01",
    ] {
        assert_eq!(read(text), "refused", "{text}");
    }
}
