//! Tests of what the search box means: the terms, what a term could be, escaping, and where a text matches.

use super::*;

fn words(input: &str) -> Vec<String> {
    terms(input)
}

/// What a term could be when the order of the person is not known (only the forms that cannot be mixed up are days).
fn shaped(term: &str) -> Shape {
    shape(term, DateOrder::Ymd)
}

#[test]
fn words_are_terms_and_a_quoted_phrase_is_one() {
    assert_eq!(words("headless content"), ["headless", "content"]);
    assert_eq!(words("  one \t two\nthree  "), ["one", "two", "three"]);
    assert_eq!(
        words("\"headless content\" cms"),
        ["headless content", "cms"]
    );
    assert_eq!(
        words("a\"b c\"d"),
        ["a", "b c", "d"],
        "a quote ends the word before it"
    );
    assert_eq!(words("\"never closed phrase"), ["never closed phrase"]);
    assert_eq!(words("\"\" \"  \""), Vec::<String>::new());
    assert!(words("").is_empty() && words("   ").is_empty());
}

#[test]
fn the_number_and_the_length_of_terms_are_limited() {
    let many = (1..=20)
        .map(|n| format!("w{n}"))
        .collect::<Vec<_>>()
        .join(" ");
    assert_eq!(words(&many).len(), MOST_TERMS);
    assert_eq!(words(&"x".repeat(500))[0].chars().count(), MOST_CHARS);
}

#[test]
fn a_uuid_is_known_by_its_groups_in_any_case() {
    let id = "3F2A9C1E-0B7D-4C55-9A1E-AA00BB11CC22";
    assert_eq!(
        shaped(id).uuid.as_deref(),
        Some("3f2a9c1e-0b7d-4c55-9a1e-aa00bb11cc22")
    );
    for not in [
        "3f2a9c1e",
        "3f2a9c1e-0b7d-4c55-9a1e",
        "3f2a9c1e-0b7d-4c55-9a1e-aa00bb11cc2",
        "zzzzzzzz-0b7d-4c55-9a1e-aa00bb11cc22",
    ] {
        assert_eq!(shaped(not).uuid, None, "{not}");
    }
}

#[test]
fn a_number_is_a_plain_decimal_and_a_whole_number_also_an_integer() {
    let s = shaped("12.50");
    assert_eq!((s.number.as_deref(), s.integer), (Some("12.50"), None));
    let s = shaped("-42");
    assert_eq!((s.number.as_deref(), s.integer), (Some("-42"), Some(-42)));
    assert_eq!(shaped("2026").integer, Some(2026));
    for not in ["", ".", "1e5", "1,000", "abc", "12abc", "1 2"] {
        assert_eq!(shaped(not).number, None, "{not:?}");
    }
    assert_eq!(
        shaped("99999999999999999999").integer,
        None,
        "too big for a 64-bit column"
    );
}

#[test]
fn a_day_is_read_from_iso_and_two_unambiguous_forms_and_must_exist() {
    for (typed, day) in [
        ("2026-11-29", "2026-11-29"),
        ("2026-11-29T10:30:00Z", "2026-11-29"),
        ("2026-11-29 10:30", "2026-11-29"),
        ("2026/11/29", "2026-11-29"),
        ("29.11.2026", "2026-11-29"),
        ("2024-02-29", "2024-02-29"),
    ] {
        assert_eq!(shaped(typed).day.as_deref(), Some(day), "{typed}");
    }
    for not in [
        "2026-13-01",
        "2025-02-29",
        "29/11/2026",
        "11-29-2026",
        "2026-1-5",
        "2026",
        "2026-11",
        // Each part must be only digits: a sign would still parse as a number (merge gate of #292, search.rs line 75).
        "2026-+1-29",
        "2026/11/+9",
        // A day with dots needs two digits, two digits and four: one of the first two short is not read (search.rs line 90).
        "29.1.2026",
        "2.12.2026",
    ] {
        assert_eq!(shaped(not).day, None, "{not}");
    }
}

// Closest test: a_day_is_read_from_iso_and_two_unambiguous_forms_and_must_exist. It reads the forms every order shares; this one
// reads the same text in two orders, so it needs its own cases.
#[test]
fn a_day_with_slashes_and_the_year_last_is_read_in_the_order_of_the_person() {
    let day = |typed: &str, order| shape(typed, order).day;
    assert_eq!(
        day("11/29/2026", DateOrder::Mdy).as_deref(),
        Some("2026-11-29")
    );
    assert_eq!(day("11/29/2026", DateOrder::Dmy), None);
    assert_eq!(
        day("03/04/2026", DateOrder::Dmy).as_deref(),
        Some("2026-04-03")
    );
    assert_eq!(
        day("03/04/2026", DateOrder::Mdy).as_deref(),
        Some("2026-03-04")
    );
    assert_eq!(
        day("3/4/2026", DateOrder::Dmy).as_deref(),
        Some("2026-04-03")
    );
    // An order that writes the year first reads no day with the year last: which number is the month is not known.
    assert_eq!(day("03/04/2026", DateOrder::Ymd), None);
    // The forms that cannot be mixed up are read in every order.
    for order in [DateOrder::Dmy, DateOrder::Mdy, DateOrder::Ymd] {
        assert_eq!(day("2026/11/29", order).as_deref(), Some("2026-11-29"));
        assert_eq!(day("29.11.2026", order).as_deref(), Some("2026-11-29"));
    }
    for not in [
        "03/04/26",
        "003/04/2026",
        "03/04/02026",
        "03/4",
        "a/b/2026",
        "03/04/2026/1",
    ] {
        assert_eq!(day(not, DateOrder::Dmy), None, "{not}");
    }
    // The text of the term stays what was typed, so it is matched as text as well.
    assert_eq!(shape("11/29/2026", DateOrder::Dmy).text, "11/29/2026");
}

#[test]
fn yes_and_no_are_booleans_in_any_case_and_a_word_that_only_looks_like_one_is_not() {
    assert_eq!(
        (
            shaped("TRUE").boolean,
            shaped("yes").boolean,
            shaped("False").boolean,
            shaped("no").boolean
        ),
        (Some(true), Some(true), Some(false), Some(false))
    );
    assert_eq!(
        (
            shaped("truest").boolean,
            shaped("1").boolean,
            shaped("").boolean
        ),
        (None, None, None)
    );
    assert_eq!(shaped("true").text, "true");
}

#[test]
fn like_characters_are_matched_as_typed() {
    assert_eq!(like_escaped("100%_sure\\"), "100\\%\\_sure\\\\");
    assert_eq!(like_escaped("plain"), "plain");
}

fn parts(text: &str, find: &[&str]) -> Vec<(String, bool)> {
    let t: Vec<String> = find.iter().map(|s| s.to_string()).collect();
    segments(text, &t)
}

#[test]
fn the_matching_text_is_cut_out_whatever_its_case() {
    let got = parts(
        "Getting started with Headless content",
        &["headless", "CONTENT"],
    );
    let seen: Vec<(&str, bool)> = got.iter().map(|(t, m)| (t.as_str(), *m)).collect();
    assert_eq!(
        seen,
        [
            ("Getting started with ", false),
            ("Headless", true),
            (" ", false),
            ("content", true)
        ]
    );
    assert_eq!(
        parts("nothing here", &["zebra"]),
        [("nothing here".to_string(), false)]
    );
    assert_eq!(parts("", &["a"]), Vec::<(String, bool)>::new());
    assert_eq!(parts("abc", &[]), [("abc".to_string(), false)]);
}

#[test]
fn terms_that_touch_or_overlap_make_one_match_and_the_parts_join_back_to_the_text() {
    let got = parts("abcdef", &["abc", "cdef"]);
    assert_eq!(
        got,
        [("abcdef".to_string(), true)],
        "overlapping terms: the longest at the earliest place, then the rest"
    );
    let joined: String = parts("Ünïcode ÄÖ ünï", &["ünï", "äö"])
        .iter()
        .map(|(t, _)| t.as_str())
        .collect();
    assert_eq!(joined, "Ünïcode ÄÖ ünï");
    assert!(
        parts("Ünïcode", &["ünï"])[0].1,
        "case folds for letters beyond ASCII"
    );
}

#[test]
fn a_uuid_is_marked_only_when_a_term_is_the_whole_uuid_as_the_server_matches_it() {
    let id = "3f2a9c1e-0b7d-4c55-9a1e-aa00bb11cc22";
    let t = |find: &[&str]| -> Vec<String> { find.iter().map(|s| s.to_string()).collect() };
    assert_eq!(
        uuid_segments(id, &t(&["a", "headless"])),
        [(id.to_string(), false)],
        "a letter of the UUID is not a match"
    );
    assert_eq!(
        uuid_segments(id, &t(&["x", &id.to_uppercase()])),
        [(id.to_string(), true)],
        "the whole UUID, in any case"
    );
    assert_eq!(
        uuid_segments(id, &t(&["3f2a9c1e"])),
        [(id.to_string(), false)]
    );
}
