//! Tests of where Tab goes inside a dialog.

use super::{wrap_to, Place};

#[test]
fn tab_on_the_last_goes_to_the_first_and_shift_tab_on_the_first_to_the_last() {
    assert_eq!(wrap_to(Place::At(2), 3, false), Some(0));
    assert_eq!(wrap_to(Place::At(0), 3, true), Some(2));
}

#[test]
fn tab_inside_the_list_is_left_to_the_browser() {
    assert_eq!(wrap_to(Place::At(0), 3, false), None);
    assert_eq!(wrap_to(Place::At(1), 3, false), None);
    assert_eq!(wrap_to(Place::At(2), 3, true), None);
    assert_eq!(wrap_to(Place::At(1), 3, true), None);
}

#[test]
fn focus_outside_or_on_the_dialog_itself_comes_in_at_the_start_or_the_end() {
    assert_eq!(wrap_to(Place::Outside, 3, false), Some(0));
    assert_eq!(wrap_to(Place::Outside, 3, true), Some(2));
}

#[test]
fn focus_on_something_else_and_a_dialog_with_nothing_to_focus_keep_the_browser_move() {
    assert_eq!(wrap_to(Place::Elsewhere, 3, false), None);
    assert_eq!(wrap_to(Place::Outside, 0, false), None);
    assert_eq!(wrap_to(Place::At(0), 0, true), None);
}
