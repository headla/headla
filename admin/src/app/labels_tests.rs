//! The label tables of the features: every value the admin shows as a badge has a readable label from the feature that owns it, and the
//! tables agree where two features show the same word (issue #182).

use super::register_all;
use crate::components::lucide::IconSet;
use crate::components::{badge_width, label_of, registered};
use crate::features::activity;
use headla_core::ACTIONS;

#[test]
fn every_action_has_a_label_that_is_not_its_raw_code() {
    register_all();
    for code in ACTIONS.iter() {
        let l = label_of(code);
        assert!(
            activity::LABELS.iter().any(|e| e.0 == *code),
            "{code} has no entry in the activity labels"
        );
        assert_ne!(l.text, *code, "{code} shows its raw code");
        assert!(!l.text.contains('_'), "{code}: {}", l.text);
    }
}

#[test]
fn every_icon_and_colour_of_every_table_is_real() {
    let set = IconSet::parse(include_str!("../../assets/lucide/icons.json")).unwrap();
    register_all();
    let tables = registered();
    assert!(!tables.is_empty(), "no feature registered a table");
    for (code, _, colour, icon) in tables.iter().flat_map(|t| t.iter()) {
        assert!(set.get(icon).is_some(), "{code}: no icon named {icon}");
        assert!(
            ["", "green", "red", "orange", "blue", "violet", "accent"].contains(colour),
            "{code}: {colour}"
        );
    }
}

#[test]
fn no_code_is_labelled_by_two_features() {
    register_all();
    let tables = registered();
    let mut seen = std::collections::HashSet::new();
    // The registry is process-wide and the badge tests register fixtures whose codes all start with "zz_": those are not features.
    for (code, ..) in tables
        .iter()
        .flat_map(|t| t.iter())
        .filter(|e| !e.0.starts_with("zz_"))
    {
        assert!(seen.insert(*code), "{code} is in two tables");
    }
}

#[test]
fn the_same_value_looks_the_same_wherever_it_is_shown() {
    register_all();
    assert_eq!(label_of("revoke").colour, label_of("revoked").colour);
    assert_eq!(label_of("cancel").colour, label_of("cancelled").colour);
    assert_eq!(label_of("published").colour, "green");
    assert_eq!(label_of("queued").text, "Queued");
}

#[test]
fn a_badge_column_fits_the_longest_action_label() {
    register_all();
    let longest = ACTIONS
        .iter()
        .map(|c| label_of(c).text.chars().count())
        .max()
        .unwrap();
    // A letter of a badge is never narrower than 7 px, so the column holds at least that many.
    assert!(badge_width(&ACTIONS) as usize >= longest * 7);
}
