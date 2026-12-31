//! Tests of PIN text handling: typing, pasting, clearing.

use super::*;

fn chars(s: &str) -> Vec<char> {
    s.chars().collect()
}

#[test]
fn only_digits_are_taken_and_no_more_than_the_length() {
    assert_eq!(clean("123 456", 6, true), chars("123456"));
    assert_eq!(clean("12-34-56-78", 6, true), chars("123456"));
    assert_eq!(clean("ab12", 6, true), chars("12"));
    assert_eq!(clean("ab12", 6, false), chars("ab12"));
    assert_eq!(clean("", 6, true), Vec::<char>::new());
}

#[test]
fn a_typed_digit_fills_its_box_and_moves_on() {
    assert_eq!(put("", 0, &chars("1"), 6), ("1".to_string(), 1));
    assert_eq!(put("1", 1, &chars("2"), 6), ("12".to_string(), 2));
    assert_eq!(put("12", 0, &chars("9"), 6), ("92".to_string(), 1));
    assert_eq!(put("12345", 5, &chars("6"), 6), ("123456".to_string(), 6));
}

#[test]
fn a_pasted_whole_code_fills_every_box_whichever_box_it_lands_in() {
    assert_eq!(put("", 0, &chars("123456"), 6), ("123456".to_string(), 6));
    assert_eq!(put("12", 3, &chars("654321"), 6), ("654321".to_string(), 6));
}

#[test]
fn a_short_paste_fills_from_the_box_it_landed_in() {
    assert_eq!(put("1", 1, &chars("234"), 6), ("1234".to_string(), 4));
    assert_eq!(
        put("123456", 4, &chars("789"), 6),
        ("123478".to_string(), 6)
    );
}

#[test]
fn clearing_a_box_leaves_the_others_and_drops_trailing_gaps() {
    assert_eq!(put("123456", 5, &[], 6), ("12345".to_string(), 5));
    assert_eq!(put("123456", 2, &[], 6).0, "12 456");
    assert_eq!(put("1", 0, &[], 6).0, "");
}

#[test]
fn a_box_shows_its_character_or_nothing() {
    assert_eq!(at("12 456", 1), "2");
    assert_eq!(at("12 456", 2), "");
    assert_eq!(at("12", 4), "");
}
