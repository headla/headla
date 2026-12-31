//! Tests of `step`: a whole sequence of events through the one pure function, with no browser.

use super::*;
use crate::platform::measure::Rect;

fn button(x: f64) -> TipTarget {
    TipTarget {
        text: "Close".into(),
        hint: String::new(),
        anchor: Rect {
            x,
            y: 10.0,
            w: 44.0,
            h: 44.0,
        },
    }
}

fn ev(kind: &str, pos: Option<(i32, i32)>) -> Ev<'_> {
    Ev {
        kind,
        pos,
        ..Ev::default()
    }
}

fn touch(kind: &str) -> Ev<'_> {
    Ev {
        pointer_type: Some("touch"),
        ..ev(kind, None)
    }
}

fn mouse(kind: &str) -> Ev<'_> {
    Ev {
        pointer_type: Some("mouse"),
        ..ev(kind, None)
    }
}

// Closest test: `a_tap_shows_no_tooltip_at_any_width` in tip_target_tests.rs, which only asks the boolean; this one runs the events.
// A width only decides where the button is (the logic has no width), so the three widths put the button at three places.
#[test]
fn a_tap_shows_no_tooltip_but_the_mouse_after_it_does_at_a_phone_tablet_and_desktop_width() {
    for width in [390.0, 768.0, 1440.0] {
        let b = button(width - 60.0);
        let at = Some((width as i32 - 40, 30));
        let mut s = State::default();
        assert_eq!(
            step(&mut s, &touch("pointerover"), Some(b.clone())).cue,
            None
        );
        let down = step(&mut s, &touch("pointerdown"), Some(b.clone()));
        assert_eq!(down.cue, Some(Cue::Dismiss), "a press takes a tooltip away");
        step(&mut s, &ev("pointerup", at), None);
        let moved_at = Some((width as i32 - 42, 29));
        let tap = step(&mut s, &ev("mouseover", moved_at), Some(b.clone()));
        assert_eq!(tap.cue, None, "no tooltip after a tap at {width}");
        step(&mut s, &mouse("pointerover"), Some(b.clone()));
        let at = Some((width as i32 - 41, 31));
        let hover = step(&mut s, &ev("mouseover", at), Some(b.clone()));
        assert_eq!(hover.cue, Some(Cue::Over(b)), "a mouse at {width}");
        assert!(s.by_pointer);
    }
}

// Closest test: `a_pointer_that_rests_does_not_count_as_a_move` in tip_target_tests.rs, which tests `moved` alone; this one is the
// sequence from the review: `mousemove`, `pointerdown` and `pointerup` also tell where the pointer is.
#[test]
fn a_pointer_that_moved_by_mousemove_and_then_rests_shows_no_tooltip() {
    let b = button(300.0);
    let mut s = State::default();
    let edge = Some((10, 10));
    let centre = Some((20, 20));
    assert!(step(&mut s, &ev("mouseover", edge), Some(b.clone()))
        .cue
        .is_some());
    step(&mut s, &ev("mousemove", centre), None);
    step(&mut s, &ev("pointerdown", centre), None);
    step(&mut s, &ev("pointerup", centre), None);
    let again = step(&mut s, &ev("mouseover", centre), Some(b));
    assert_eq!(again.cue, None, "the page changed under a resting pointer");
}

// Closest test: `a_resting_pointer_does_not_keep_the_tooltip_of_the_button_it_left` in tip_target_tests.rs; same rule, through `step`: a
// resting `mouseover` on a button during the wait does not end the wait.
#[test]
fn a_resting_mouseover_on_a_button_does_not_end_the_wait() {
    let b = button(300.0);
    let mut s = State::default();
    step(&mut s, &ev("mouseover", Some((10, 10))), Some(b.clone()));
    let left = step(&mut s, &ev("mouseover", Some((500, 500))), None);
    assert_eq!(left.wait, WaitStep::Start);
    step(&mut s, &ev("mousemove", Some((20, 20))), None);
    let rest = step(&mut s, &ev("mouseover", Some((20, 20))), Some(b));
    assert_eq!(rest.cue, None);
    assert_eq!(rest.wait, WaitStep::Leave);
}
