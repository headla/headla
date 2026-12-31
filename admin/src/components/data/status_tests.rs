//! Tests of the badge and its registry: a feature registers its labels, the badge looks a code up in them, shows a value nobody labelled
//! readably, and a badge column is as wide as the longest label it can show (issues #104 and #182). The tables of the features are tested
//! in `app/labels_tests.rs`.

use super::super::text_width::CHAR_PX;
use super::*;

/// Codes no feature uses, so these tests never meet a real label.
const MINE: &[Entry] = &[
    ("zz_first", "First thing", "green", "check"),
    ("zz_second", "A much longer second thing", "red", "x"),
];
const OTHER: &[Entry] = &[
    ("zz_first", "Shadowed", "blue", "x"),
    ("zz_third", "Third", "", "clock"),
];

#[test]
fn a_registered_label_is_found_and_the_first_table_wins() {
    register_labels(MINE);
    register_labels(OTHER);
    register_labels(OTHER);
    let l = label_of("zz_first");
    assert_eq!(
        (l.text.as_str(), l.colour, l.icon),
        ("First thing", "green", "check")
    );
    assert_eq!(label_of("zz_third").text, "Third");
    let tables = REGISTERED.lock().unwrap();
    let seen = tables.iter().filter(|t| std::ptr::eq(**t, OTHER)).count();
    assert_eq!(seen, 1, "registering a table again changes nothing");
}

#[test]
fn a_value_nobody_labelled_is_shown_readably() {
    let l = label_of("some_new_code");
    assert_eq!(l.text, "Some new code");
    assert_eq!(l.colour, "accent");
}

#[test]
fn the_badge_column_fits_the_longest_label_and_grows_with_it() {
    register_labels(MINE);
    let all = badge_width(&["zz_first", "zz_second"]);
    let longest = label_of("zz_second").text.chars().count();
    assert!(all as f64 >= longest as f64 * CHAR_PX + CHROME_PX);
    assert!(badge_width(&["zz_first"]) < all);
    assert_eq!(badge_width(&[]), CHROME_PX as u32);
}
