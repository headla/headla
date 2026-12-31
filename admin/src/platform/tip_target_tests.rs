//! Tests of the module next to this file.

use super::super::tip_pointer::{from_press, moved, pointer_may_show, wait_step, WaitStep};
use super::*;
use std::cell::Cell;

fn target() -> TipTarget {
    TipTarget {
        text: "Close".into(),
        hint: String::new(),
        anchor: Rect::default(),
    }
}

#[test]
fn the_pointer_and_the_keyboard_each_show_a_tooltip_and_leaving_hides_it() {
    let t = target();
    assert_eq!(
        cue_for("mouseover", "", Some(t.clone()), false, false, true),
        Some(Cue::Over(t.clone()))
    );
    assert_eq!(
        cue_for("mouseover", "", None, false, false, true),
        Some(Cue::Away)
    );
    assert_eq!(
        cue_for("mouseover", "", None, true, false, true),
        None,
        "on the tooltip: it stays"
    );
    assert_eq!(
        cue_for("focusin", "", Some(t.clone()), false, true, true),
        Some(Cue::Focus(t.clone()))
    );
    assert_eq!(
        cue_for("focusin", "", Some(t), false, false, true),
        Some(Cue::Dismiss),
        "focus from a click shows none"
    );
    assert_eq!(
        cue_for("focusout", "", None, false, false, true),
        Some(Cue::Dismiss)
    );
}

// Closest test: the one above; it is about showing, this one about what takes a tooltip away without a wait.
#[test]
fn escape_a_click_and_scrolling_take_the_tooltip_away_at_once() {
    assert_eq!(
        cue_for("keydown", "Escape", None, false, false, true),
        Some(Cue::Dismiss)
    );
    assert_eq!(cue_for("keydown", "a", None, false, false, true), None);
    assert_eq!(
        cue_for("pointerdown", "", None, false, false, true),
        Some(Cue::Dismiss)
    );
    assert_eq!(
        cue_for("scroll", "", None, false, false, true),
        Some(Cue::Dismiss)
    );
}

// Closest test: the first one above (what the tooltip is for); this one is about what it says: the label and the keys.
#[test]
fn the_tooltip_says_the_label_and_the_keys_of_the_button() {
    assert_eq!(with_keys("Close", ""), "Close");
    assert_eq!(with_keys("Hide menu", "["), "Hide menu ([)");
    assert_eq!(
        with_keys("More ways to save", "Control+S Meta+S"),
        "More ways to save (Ctrl+S or ⌘S)"
    );
}

// Closest test: the first one above; it is about the pointer, this one about a tooltip that the keyboard showed.
#[test]
fn a_tooltip_from_the_keyboard_stays_when_the_pointer_moves_elsewhere() {
    assert_eq!(cue_for("mouseover", "", None, false, false, false), None);
    assert_eq!(
        cue_for("mouseover", "", None, false, false, true),
        Some(Cue::Away)
    );
}

// Closest test: the first one above (what the pointer does); this one is about a pointer that rests while the page changes under it.
#[test]
fn a_pointer_that_rests_does_not_count_as_a_move() {
    let last = Cell::new(None);
    assert!(moved(&last, (10, 20)), "the first place is a move");
    assert!(
        !moved(&last, (10, 20)),
        "the same place again (the page changed) is none"
    );
    assert!(moved(&last, (11, 20)));
}

// The closest test is `a_tooltip_from_the_keyboard_stays_when_the_pointer_moves_elsewhere`; it is about the pointer after a focus, this one
// about a focus after the pointer. A screen reader moves the focus with no key, so a press must not count for ever.
#[test]
fn a_focus_belongs_to_a_press_only_while_the_pointer_is_down_and_just_after() {
    assert!(from_press(f64::INFINITY, 9000.0), "the pointer is down");
    assert!(from_press(1000.0, 1060.0), "the drop sets the focus");
    assert!(from_press(1000.0, 1499.0));
    assert!(!from_press(1000.0, 1500.0), "somebody else moved it");
    assert!(!from_press(f64::NEG_INFINITY, 0.0), "a key was pressed");
}

// Closest test: `a_tooltip_from_the_keyboard_stays_when_the_pointer_moves_elsewhere`; it is about the pointer going away, this one about
// the pointer arriving on the button whose focus tooltip shows (focus, then hover, then leave).
#[test]
fn the_pointer_on_the_button_of_a_focus_tooltip_does_not_make_it_a_pointer_tooltip() {
    use super::super::tip_follow::opened_by_pointer;
    let mut focused = None;
    assert!(!opened_by_pointer(&mut focused, &Cue::Focus(target())));
    assert!(
        !opened_by_pointer(&mut focused, &Cue::Over(target())),
        "the same button"
    );
    let other = TipTarget {
        text: "Other".into(),
        ..target()
    };
    assert!(
        opened_by_pointer(&mut focused, &Cue::Over(other.clone())),
        "another button"
    );
    assert!(
        opened_by_pointer(&mut focused, &Cue::Over(target())),
        "the focus tooltip is gone by then"
    );
    assert!(!opened_by_pointer(&mut focused, &Cue::Dismiss));
}

// Closest test: `a_pointer_that_rests_does_not_count_as_a_move`; it is about which `mouseover` names a button, this one about which
// `mouseover` ends the wait after the pointer left (during the wait the tooltip no longer counts as the pointer's, so no cue comes).
#[test]
fn a_resting_pointer_does_not_keep_the_tooltip_of_the_button_it_left() {
    assert_eq!(
        wait_step("mouseover", false, Some(&Cue::Away)),
        WaitStep::Start
    );
    assert_eq!(
        wait_step("mouseover", false, None),
        WaitStep::Leave,
        "the page changed under the pointer: the wait runs on"
    );
    assert_eq!(
        wait_step("mouseover", true, None),
        WaitStep::Cancel,
        "the pointer is on the tooltip"
    );
    assert_eq!(
        wait_step("focusin", false, Some(&Cue::Dismiss)),
        WaitStep::Cancel
    );
    assert_eq!(wait_step("mousemove", false, None), WaitStep::Leave);
}

// Closest test: the one above; it is about a `mouseover` that the page made, this one about one that a touch made.
#[test]
fn a_tap_shows_no_tooltip_at_any_width() {
    assert!(!pointer_may_show("mouseover", true, false), "after a touch");
    assert!(pointer_may_show("mouseover", false, false), "a mouse");
    assert!(
        !pointer_may_show("mouseover", false, true),
        "a resting pointer"
    );
    assert!(
        pointer_may_show("focusin", true, false),
        "the keyboard after a touch"
    );
}
