//! Tests of the part of a file a request asks for. The closest tests, `send_tests.rs`, check whole answers; reading the `Range` header is a module
//! of its own, so its cases are here.

use super::*;
use axum::http::HeaderValue;

const ETAG: &str = "\"abc\"";

fn asking(pairs: &[(&'static str, &str)]) -> HeaderMap {
    let mut h = HeaderMap::new();
    for (name, value) in pairs {
        if let Ok(v) = HeaderValue::from_str(value) {
            h.insert(*name, v);
        }
    }
    h
}

fn of_ten(range: &str) -> Wanted {
    wanted(&asking(&[("range", range)]), 10, ETAG)
}

fn some(start: u64, len: u64) -> Wanted {
    Wanted::Part { start, len }
}

#[test]
fn a_range_in_the_middle_a_suffix_and_an_open_range_are_parts() {
    assert_eq!(of_ten("bytes=2-5"), some(2, 4), "in the middle");
    assert_eq!(of_ten("bytes=-3"), some(7, 3), "the last three bytes");
    assert_eq!(of_ten("bytes=4-"), some(4, 6), "from byte 4 to the end");
    assert_eq!(of_ten("bytes=0-0"), some(0, 1), "the first byte");
    assert_eq!(
        of_ten("bytes=8-100"),
        some(8, 2),
        "an end past the file stops at it"
    );
    assert_eq!(
        of_ten("bytes=-50"),
        some(0, 10),
        "a suffix longer than the file is all of it"
    );
    assert_eq!(of_ten("BYTES=2-5"), some(2, 4), "the unit has no case");
}

#[test]
fn two_ranges_and_ranges_outside_the_file_are_refused() {
    assert_eq!(of_ten("bytes=0-1,4-5"), Wanted::Unsatisfiable, "two ranges");
    assert_eq!(
        of_ten("bytes=10-"),
        Wanted::Unsatisfiable,
        "starts at the end"
    );
    assert_eq!(of_ten("bytes=99-200"), Wanted::Unsatisfiable);
    assert_eq!(of_ten("bytes=-0"), Wanted::Unsatisfiable, "no bytes");
    let empty = wanted(&asking(&[("range", "bytes=0-")]), 0, ETAG);
    assert_eq!(empty, Wanted::Unsatisfiable, "an empty file has no part");
}

#[test]
fn a_range_that_is_not_one_is_ignored_and_the_whole_file_sent() {
    for bad in [
        "items=0-1",
        "bytes=5-2",
        "bytes=a-b",
        "bytes=",
        "bytes=-",
        "bytes=1-2-3",
        "0-1",
        // A sign is not a digit, though a number parser would take it.
        "bytes=+1-5",
        "bytes=-+3",
        "bytes=+4-",
    ] {
        assert_eq!(of_ten(bad), Wanted::Whole, "{bad}");
    }
    assert_eq!(
        wanted(&HeaderMap::new(), 10, ETAG),
        Wanted::Whole,
        "no range"
    );
}

#[test]
fn if_range_sends_the_part_only_while_the_file_is_the_same() {
    let with = |tag: &str| {
        wanted(
            &asking(&[("range", "bytes=2-5"), ("if-range", tag)]),
            10,
            ETAG,
        )
    };
    assert_eq!(with(ETAG), some(2, 4), "the same file");
    assert_eq!(with("\"other\""), Wanted::Whole, "another file: all of it");
    assert_eq!(with("W/\"abc\""), Wanted::Whole, "a weak tag never matches");
    assert_eq!(
        with("Sat, 19 Dec 2026 10:00:00 GMT"),
        Wanted::Whole,
        "a date: no date is sent, so all of it"
    );
    // Bytes above 0x7F cannot be read as text and can never equal the tag (#1236).
    assert_eq!(
        with("\"\u{e9}\u{ff}\""),
        Wanted::Whole,
        "an unreadable value: all of it"
    );
}
