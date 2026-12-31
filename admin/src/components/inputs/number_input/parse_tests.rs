//! Tests of number parsing and formatting per locale, and of stepping: numbers are exact decimal text, never a float.

use super::*;

#[test]
fn the_decimal_separator_follows_the_language() {
    for (locale, want) in [
        ("en-US", '.'),
        ("en", '.'),
        ("de-DE", ','),
        ("fr", ','),
        ("pt-BR", ','),
        ("ja-JP", '.'),
        ("ru-RU", ','),
        ("zh", '.'),
        // Browser locales, not the languages of the admin: a Spanish browser writes `1,5` (issue #427).
        ("es-ES", ','),
        ("es-MX", ','),
        ("es-AR", ','),
        ("es", ','),
    ] {
        assert_eq!(decimal_of(locale), want, "{locale}");
    }
}

#[test]
fn numbers_are_written_with_the_locale_separator() {
    assert_eq!(format_number("12.5", '.'), "12.5");
    assert_eq!(format_number("12.5", ','), "12,5");
    assert_eq!(format_number("3", ','), "3");
    assert_eq!(format_number("-0.25", ','), "-0,25");
    assert_eq!(
        format_number("1234.50", ','),
        "1234,50",
        "trailing zeros stay"
    );
}

#[test]
fn typed_numbers_are_read_by_locale() {
    let read = |s: &str, d: char| parse_number(s, d).unwrap_or_default();
    assert_eq!(read("12.5", '.'), "12.5");
    assert_eq!(read("12,5", ','), "12.5");
    assert_eq!(read("-3", '.'), "-3");
    assert_eq!(read(" 1 234,5 ", ','), "1234.5");
    assert_eq!(read("1,234.5", '.'), "1234.5");
    assert_eq!(read("1.234,5", ','), "1234.5");
    assert_eq!(
        read("1.500", ','),
        "1500",
        "a dot before three digits is a grouping mark in German"
    );
    assert_eq!(read("1,500", '.'), "1500", "and a comma in English");
    assert_eq!(read("1.5", ','), "1.5");
    assert_eq!(read("1,5", '.'), "1.5");
    assert_eq!(
        read("1,234.50", '.'),
        "1234.50",
        "1,234.50 stays 1234.50, not 1234.5"
    );
    assert_eq!(read("19.99", '.'), "19.99");
    assert_eq!(read("0.30000000000000004", '.'), "0.30000000000000004");
    assert_eq!(read("+5", '.'), "5");
}

#[test]
fn text_that_is_not_a_number_is_refused() {
    for bad in ["", "abc", "1..2", "--1", "1e5", "NaN", "1.2.3x", "1,2,3"] {
        assert_eq!(parse_number(bad, '.'), None, "{bad}");
    }
}

#[test]
fn what_is_written_is_read_back() {
    for dec in ['.', ','] {
        for v in [
            "0",
            "1",
            "-7",
            "12.5",
            "0.001",
            "1234.5678",
            "-0.25",
            "1000000",
            "1234.50",
            "19.99",
        ] {
            assert_eq!(
                parse_number(&format_number(v, dec), dec).as_deref(),
                Some(v),
                "{v} with {dec}"
            );
        }
    }
}

#[test]
fn stepping_adds_the_step_and_keeps_the_places_and_the_range() {
    let go = |v, n, step, lo: Option<&str>, hi: Option<&str>| stepped(v, n, step, lo, hi);
    assert_eq!(go("5", 1, "1", Some("0"), Some("10")), "6");
    assert_eq!(go("10", 1, "1", Some("0"), Some("10")), "10");
    assert_eq!(go("0", -1, "1", Some("0"), Some("10")), "0");
    assert_eq!(go("0.1", 2, "0.1", None, None), "0.3", "no float noise");
    assert_eq!(go("19.99", 1, "1", None, None), "20.99");
    assert_eq!(go("20.99", -1, "1", None, None), "19.99");
    assert_eq!(go("1234.5", 1, "1", None, None), "1235.5");
    assert_eq!(
        go("100.00", 1, "1", None, None),
        "101.00",
        "the places are kept"
    );
    assert_eq!(
        go("5", 1, "0.5", None, None),
        "5.5",
        "a step with places gives the value places"
    );
    assert_eq!(go("1.5", 1, "0.25", None, None), "1.75");
    assert_eq!(
        go("7", 1, "5", Some("0"), Some("100")),
        "12",
        "the step is added to the value, not to a grid"
    );
    assert_eq!(go("5", 10, "1", Some("0"), Some("8")), "8");
    assert_eq!(go("-0.5", 1, "1", None, None), "0.5");
    assert_eq!(clamp("-1", Some("0"), None), "0");
    assert_eq!(clamp("1.50", Some("0"), Some("2")), "1.50");
}

#[test]
fn a_value_that_is_not_a_number_steps_from_the_minimum_or_zero() {
    assert_eq!(stepped("", 1, "1", Some("10"), None), "11");
    assert_eq!(stepped("x", 1, "1", None, None), "1");
    assert_eq!(
        stepped("5", 1, "nope", None, None),
        "6",
        "a step that is not a number is one"
    );
}

#[test]
fn the_box_is_as_wide_as_the_range_asks_and_ten_characters_without_one() {
    assert_eq!(width_chars(None, None), 10);
    assert_eq!(
        width_chars(Some("0"), Some("100")),
        7,
        "the longest limit and room for the sign and a decimal"
    );
    assert_eq!(width_chars(Some("0"), Some("1000000")), 11);
    assert_eq!(
        width_chars(Some("-99999999999999999999"), None),
        18,
        "never wider than eighteen"
    );
    assert_eq!(width_chars(Some("1"), Some("2")), 5);
}

#[test]
fn the_style_of_the_box_has_the_width_and_room_for_the_steppers() {
    assert_eq!(box_style(None, None), "--chars:10");
    assert_eq!(box_style(Some("0"), Some("100")), "--chars:7");
}

#[test]
fn only_plain_decimal_text_is_read_as_a_float() {
    assert_eq!(as_float("12.50"), Some(12.5));
    assert_eq!(as_float("-3"), Some(-3.0));
    for text in ["", "4-2", "1e1", "inf", "NaN"] {
        assert_eq!(as_float(text), None, "{text}");
    }
}
