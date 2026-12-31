//! Percent-encoding of a part of an address. A new test file: the closest tests are those of `encode` in
//! `services/src/auth/providers/pkce.rs` and `place_tests.rs` of the admin, which keep testing their callers; the shared
//! function now lives in the core, so its own cases are here.

use super::*;

/// A decode that never ends holds the whole run. A new test: the closest is `a_cut_off_or_bad_escape_is_kept_as_it_was_written`, but a
/// test cannot stop its own call once it loops, so only a watchdog beside it turns the loop into a failure. Its name sorts first.
#[test]
fn a_bounded_time_is_enough_to_decode_every_kind_of_text() {
    headla_testroot::watchdog::finishes_within(10, "the percent decoder", || {
        for text in ["", "ab", "a+b", "%41", "%4", "%zz", "%41%42", "%C3%A9"] {
            decode(text);
        }
    });
}

#[test]
fn only_the_unreserved_characters_stay_as_they_are() {
    assert_eq!(encode("a-b_c.d~e"), "a-b_c.d~e");
    assert_eq!(encode("AZaz09"), "AZaz09");
    assert_eq!(encode("a b&c=d/é"), "a%20b%26c%3Dd%2F%C3%A9");
    assert_eq!(encode("100%+?#"), "100%25%2B%3F%23");
    assert_eq!(encode(""), "");
}

#[test]
fn every_hex_digit_in_either_case_is_read_in_both_places_of_an_escape() {
    let digits = "0123456789abcdef";
    for (value, lower) in (0u8..).zip(digits.chars()) {
        for d in [lower, lower.to_ascii_uppercase()] {
            let low = char::from(0x40 + value);
            assert_eq!(decode(&format!("%4{d}")), low.to_string(), "%4{d}");
            let high = String::from_utf8_lossy(&[16 * value + 0x0F]).into_owned();
            assert_eq!(decode(&format!("%{d}F")), high, "%{d}F");
        }
    }
    assert_eq!(decode("%41"), "A");
    assert_eq!(decode("%7a%7A"), "zz");
    assert_eq!(decode("%20"), " ");
    assert_eq!(decode("%00"), "\0");
}

#[test]
fn a_plus_sign_is_a_space_and_an_escaped_one_stays_a_plus_sign() {
    assert_eq!(decode("a+b"), "a b");
    assert_eq!(decode("++"), "  ");
    assert_eq!(decode("%2B"), "+");
    assert_eq!(decode("1%2b1+%3D+2"), "1+1 = 2");
}

#[test]
fn a_cut_off_or_bad_escape_is_kept_as_it_was_written() {
    for kept in ["%", "%4", "a%4", "%zz", "%4g", "%g4", "% 1", "100%", "x%-1"] {
        assert_eq!(decode(kept), kept, "{kept}");
    }
    assert_eq!(decode("%%41"), "%A", "a lone % before an escape");
    assert_eq!(decode("%4%41"), "%4A");
    assert_eq!(decode("%41%"), "A%");
}

#[test]
fn several_escapes_in_a_row_and_the_text_between_them_are_read_in_order() {
    assert_eq!(decode("%41%42%43"), "ABC");
    assert_eq!(decode("a%41b%42c"), "aAbBc");
    assert_eq!(decode("plain-text_1.2~"), "plain-text_1.2~");
    assert_eq!(decode(""), "");
}

#[test]
fn escaped_non_ascii_bytes_make_their_characters_and_a_broken_one_is_replaced() {
    assert_eq!(decode("%C3%A9t%C3%A9"), "été");
    assert_eq!(decode("%E2%82%AC5"), "€5");
    assert_eq!(decode("%F0%9F%A6%80"), "🦀");
    assert_eq!(decode("é"), "é", "a character written as it is stays");
    assert_eq!(decode("%FF"), "\u{FFFD}", "a byte that is no character");
    assert_eq!(decode("a%C3"), "a\u{FFFD}", "a character cut off");
    let text = "a b&c=d/é+100%";
    assert_eq!(
        decode(&encode(text)),
        text,
        "decode reads what encode writes"
    );
}
