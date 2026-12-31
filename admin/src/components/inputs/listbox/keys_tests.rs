//! Tests of the listbox keyboard rules: moving, skipping disabled options, type-ahead, search.

use super::*;

const ALL: [bool; 5] = [true; 5];

#[test]
fn keys_map_to_moves() {
    assert_eq!(move_of("ArrowDown"), Some(Move::Next));
    assert_eq!(move_of("ArrowUp"), Some(Move::Prev));
    assert_eq!(move_of("Home"), Some(Move::First));
    assert_eq!(move_of("End"), Some(Move::Last));
    assert_eq!(move_of("PageDown"), Some(Move::PageDown));
    assert_eq!(move_of("PageUp"), Some(Move::PageUp));
    assert_eq!(move_of("a"), None);
    assert_eq!(move_of("Enter"), None);
}

#[test]
fn arrows_move_one_option_and_stop_at_the_ends() {
    assert_eq!(step(Some(1), &ALL, Move::Next), Some(2));
    assert_eq!(
        step(Some(4), &ALL, Move::Next),
        Some(4),
        "the last option stays"
    );
    assert_eq!(
        step(Some(0), &ALL, Move::Prev),
        Some(0),
        "the first option stays"
    );
    assert_eq!(step(None, &ALL, Move::Next), Some(0));
    assert_eq!(step(None, &ALL, Move::Prev), Some(4));
    assert_eq!(step(Some(2), &ALL, Move::First), Some(0));
    assert_eq!(step(Some(2), &ALL, Move::Last), Some(4));
}

#[test]
fn page_keys_jump_ten_options_or_to_the_end() {
    let many = vec![true; 25];
    assert_eq!(step(Some(2), &many, Move::PageDown), Some(12));
    assert_eq!(step(Some(20), &many, Move::PageDown), Some(24));
    assert_eq!(step(Some(12), &many, Move::PageUp), Some(2));
    assert_eq!(step(Some(3), &many, Move::PageUp), Some(0));
}

#[test]
fn disabled_options_are_skipped() {
    let enabled = [true, false, false, true, true];
    assert_eq!(step(Some(0), &enabled, Move::Next), Some(3));
    assert_eq!(step(Some(3), &enabled, Move::Prev), Some(0));
    let end_disabled = [true, true, false];
    assert_eq!(step(Some(1), &end_disabled, Move::Last), Some(1));
    assert_eq!(step(Some(0), &[false, false], Move::Next), None);
    assert_eq!(step(None, &[], Move::Next), None);
    let first_off = [false, true, true];
    assert_eq!(step(None, &first_off, Move::First), Some(1));
}

#[test]
fn type_ahead_finds_the_first_label_that_starts_with_the_text() {
    let labels = ["Apple", "Banana", "Blueberry", "Cherry", "Apricot"];
    assert_eq!(type_ahead(&labels, &ALL, None, "b"), Some(1));
    assert_eq!(type_ahead(&labels, &ALL, None, "bl"), Some(2));
    assert_eq!(type_ahead(&labels, &ALL, None, "BL"), Some(2), "any case");
    assert_eq!(type_ahead(&labels, &ALL, Some(1), "bl"), Some(2));
    assert_eq!(type_ahead(&labels, &ALL, None, "z"), None);
    assert_eq!(type_ahead(&labels, &ALL, None, ""), None);
}

#[test]
fn the_same_letter_again_cycles_through_the_matches() {
    let labels = ["Apple", "Banana", "Blueberry", "Cherry", "Apricot"];
    assert_eq!(type_ahead(&labels, &ALL, Some(1), "bb"), Some(2));
    assert_eq!(type_ahead(&labels, &ALL, Some(2), "bb"), Some(1));
    assert_eq!(type_ahead(&labels, &ALL, Some(0), "aa"), Some(4));
    assert_eq!(type_ahead(&labels, &ALL, Some(4), "aa"), Some(0));
}

#[test]
fn type_ahead_skips_disabled_options() {
    let labels = ["Apple", "Avocado", "Banana"];
    assert_eq!(type_ahead(&labels, &[true, false, true], None, "av"), None);
    assert_eq!(
        type_ahead(&labels, &[false, true, true], None, "a"),
        Some(1)
    );
}

#[test]
fn a_search_keeps_the_labels_with_every_word() {
    let labels = ["Data model", "Roles & permissions", "API tokens", "Jobs"];
    assert_eq!(filter(&labels, ""), vec![0, 1, 2, 3]);
    assert_eq!(filter(&labels, "o"), vec![0, 1, 2, 3]);
    assert_eq!(filter(&labels, "tok"), vec![2]);
    assert_eq!(filter(&labels, "ROLES per"), vec![1]);
    assert_eq!(filter(&labels, "zzz"), Vec::<usize>::new());
    // An option with a second line (the email under a person's name, issue #393) is found by either.
    let people = [
        super::super::Opt::new("u-1", "Mara Lindqvist").described("author@example.com"),
        super::super::Opt::new("u-2", "Erin Editor").described("editor@example.com"),
    ];
    let shown = |q: &str| super::super::state::shown_of(&people, q);
    assert_eq!(shown("erin"), vec![1]);
    assert_eq!(shown("author@"), vec![0]);
    assert_eq!(shown("example mara"), vec![0]);
}
