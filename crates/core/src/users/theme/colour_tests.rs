//! Reading colours strictly, mixing them, and the WCAG contrast ratio.

use super::*;

#[test]
fn only_seven_character_hex_is_a_stored_colour() {
    assert_eq!(parse_hex("#0e9f8e"), Some((14.0, 159.0, 142.0)));
    assert_eq!(parse_hex("#FFFFFF"), Some((255.0, 255.0, 255.0)));
    for bad in [
        "",
        "#fff",
        "0e9f8e",
        "#0e9f8",
        "#0e9f8e0",
        "#0e9f8g",
        "red",
        "#0e9f8e;}",
        "#0e9f8e\n",
        "rgb(1,2,3)",
        " #0e9f8e",
        "url(x)",
        "#+e9f8e",
        "#0e 9f8e",
    ] {
        assert_eq!(parse_hex(bad), None, "{bad:?}");
    }
}

#[test]
fn the_forms_of_the_token_files_are_read() {
    assert_eq!(parse_css("#fff"), Some(((255.0, 255.0, 255.0), 1.0)));
    assert_eq!(parse_css("white"), Some(((255.0, 255.0, 255.0), 1.0)));
    assert_eq!(parse_css(" #2f6fe0 "), Some(((47.0, 111.0, 224.0), 1.0)));
    assert_eq!(
        parse_css("rgba(90, 155, 252, 0.16)"),
        Some(((90.0, 155.0, 252.0), 0.16))
    );
    assert_eq!(parse_css("var(--gray-6)"), None);
}

#[test]
fn the_contrast_of_black_on_white_is_21_and_of_a_colour_on_itself_is_1() {
    let (black, white) = ((0.0, 0.0, 0.0), (255.0, 255.0, 255.0));
    assert!((ratio(black, white) - 21.0).abs() < 1e-9);
    assert!((ratio(white, black) - 21.0).abs() < 1e-9);
    assert!((ratio(white, white) - 1.0).abs() < 1e-9);
}

#[test]
fn mixing_and_writing_colours() {
    let (black, white) = ((0.0, 0.0, 0.0), (255.0, 255.0, 255.0));
    assert_eq!(hex(mix(black, white, 0.5)), "#808080");
    assert_eq!(hex(blend((black, 0.0), white)), "#ffffff");
    assert_eq!(hex((300.0, -4.0, 15.4)), "#ff000f");
    assert_eq!(rgba((90.0, 155.0, 252.0), 0.12), "rgba(90, 155, 252, 0.12)");
}

#[test]
fn only_token_names_may_be_set_on_the_page() {
    for ok in ["--primary", "--gray-9", "--primary-light-hover"] {
        assert!(is_token_name(ok), "{ok}");
    }
    let long = format!("--{}", "a".repeat(41));
    for bad in [
        "",
        "--",
        "primary",
        "--Primary",
        "--a b",
        "--a;b",
        "--a:b",
        "-- x",
        "--a/*",
        "--\u{e9}",
        long.as_str(),
    ] {
        assert!(!is_token_name(bad), "{bad:?}");
    }
}

#[test]
fn only_hex_and_rgba_colours_may_be_set_on_the_page_and_what_rgba_writes_is_one() {
    for ok in [
        "#0e9f8e",
        "#000000",
        "rgba(90, 155, 252, 0.12)",
        "rgba(0, 0, 0, 1)",
    ] {
        assert!(is_token_value(ok), "{ok}");
    }
    assert!(is_token_value(&rgba((90.0, 155.0, 252.0), 0.07)));
    assert!(is_token_value(&hex((1.0, 2.0, 3.0))));
    for bad in [
        "",
        "#0E9F8E",
        "#fff",
        "red",
        "url(x)",
        "#0e9f8e;}",
        "rgba(1,2,3,4)",
        "rgba(1, 2, 3)",
        "rgba(1, 2, 3, 0.1) x",
        "rgba(1000, 2, 3, 0.1)",
        "rgba(a, 2, 3, 0.1)",
        "rgba(1, 2, 3, 0.1; x)",
        "var(--x)",
        "#0e9f8e ",
        "expression(1)",
        "rgba(, , , )",
    ] {
        assert!(!is_token_value(bad), "{bad:?}");
    }
}

#[test]
fn the_hue_is_read_from_the_strongest_channel() {
    // Worked by hand: the six corners of the colour wheel, a colour between two of them, and a grey (which has no hue).
    let cases = [
        ((255.0, 0.0, 0.0), 0.0),
        ((255.0, 255.0, 0.0), 60.0),
        ((0.0, 255.0, 0.0), 120.0),
        ((0.0, 255.0, 255.0), 180.0),
        ((0.0, 0.0, 255.0), 240.0),
        ((255.0, 0.0, 255.0), 300.0),
        ((255.0, 0.0, 128.0), 329.882_352_941_176_5),
        ((90.0, 90.0, 90.0), 0.0),
        ((1.0, 0.5, 0.0), 30.0),
        // Colours that are not pure: the weakest channel is above zero, so each branch (red, green, blue strongest) works
        // with max - min, not max alone. Worked by hand: d = 153 in each, and the fraction is a third or two thirds.
        ((204.0, 153.0, 51.0), 40.0),
        ((102.0, 204.0, 51.0), 100.0),
        ((51.0, 102.0, 204.0), 220.0),
        ((128.0, 128.0, 128.0), 0.0),
    ];
    for (c, h) in cases {
        assert!((hue(c) - h).abs() < 1e-9, "{c:?}: {} not {h}", hue(c));
    }
}
