//! Tests of colour reading and writing.

use super::*;

#[test]
fn hex_colours_are_read_with_or_without_the_hash_and_in_short_form() {
    assert_eq!(parse_color("#0e9f8e"), Some((14, 159, 142)));
    assert_eq!(parse_color("0E9F8E"), Some((14, 159, 142)));
    assert_eq!(parse_color("  #0fa "), Some((0, 255, 170)));
    assert_eq!(parse_color("fff"), Some((255, 255, 255)));
}

#[test]
fn rgb_text_is_read_with_commas_or_spaces() {
    assert_eq!(parse_color("rgb(14, 159, 142)"), Some((14, 159, 142)));
    assert_eq!(parse_color("RGB(14,159,142)"), Some((14, 159, 142)));
    assert_eq!(parse_color("rgb(14 159 142)"), Some((14, 159, 142)));
}

#[test]
fn a_css_colour_name_is_read_in_any_case() {
    assert_eq!(parse_color("tomato"), Some((255, 99, 71)));
    assert_eq!(parse_color("  Tomato "), Some((255, 99, 71)));
    assert_eq!(parse_color("RebeccaPurple"), Some((102, 51, 153)));
    assert_eq!(parse_color("grey"), parse_color("gray"));
    assert_eq!(parse_color("white"), Some((255, 255, 255)));
    assert_eq!(to_hex(parse_color("tomato").unwrap()), "#ff6347");
}

#[test]
fn the_name_table_is_the_css_list_without_repeats() {
    use super::super::names::NAMES;
    assert_eq!(NAMES.len(), 148);
    let mut seen = std::collections::BTreeSet::new();
    for (name, rgb) in NAMES {
        assert!(name.bytes().all(|b| b.is_ascii_lowercase()), "{name}");
        assert!(seen.insert(name), "{name} is listed twice");
        let want = (
            (rgb >> 16) as u8,
            (rgb >> 8 & 0xff) as u8,
            (rgb & 0xff) as u8,
        );
        assert_eq!(parse_color(name), Some(want), "{name}");
    }
}

#[test]
fn text_that_is_not_a_colour_is_refused() {
    for bad in [
        "",
        "#12",
        "#12345",
        "#1234567",
        "xyz",
        "rgb(1,2)",
        "rgb(256,0,0)",
        "rgb(a,b,c)",
        "#ggg",
    ] {
        assert_eq!(parse_color(bad), None, "{bad}");
    }
}

#[test]
fn every_colour_survives_hex_and_rgb_round_trips() {
    for c in [
        (0, 0, 0),
        (255, 255, 255),
        (14, 159, 142),
        (1, 2, 3),
        (200, 100, 50),
    ] {
        assert_eq!(parse_color(&to_hex(c)), Some(c));
        assert_eq!(parse_color(&to_rgb_text(c)), Some(c));
    }
    assert_eq!(to_hex((14, 159, 142)), "#0e9f8e");
}
