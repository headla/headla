//! Following the button of the tooltip that shows (issue #511). A list is drawn again after a drop or a save and its rows change places: a
//! tooltip that stayed where its button was covered another button (the handle of the row itself, so it could not be dragged again).

use super::measure::Rect;
use super::tip_target::{Cue, TipTarget};
use gloo_timers::callback::Interval;
use std::cell::RefCell;

/// How often the button of the tooltip is looked at, in milliseconds.
const LOOK: u32 = 100;

/// What the tooltip shown for `was` does when its button is at `now` (`None`: it is off the page). One the keyboard showed goes with its
/// button, which still has the focus; one the pointer showed goes away, as the pointer is no longer on the button.
pub fn cue_after_move(was: &TipTarget, now: Option<Rect>, by_pointer: bool) -> Option<Cue> {
    let near = |at: Rect| (at.x - was.anchor.x).abs() < 1.0 && (at.y - was.anchor.y).abs() < 1.0;
    match now {
        Some(at) if near(at) => None,
        Some(at) if !by_pointer => Some(Cue::Focus(TipTarget {
            text: was.text.clone(),
            hint: was.hint.clone(),
            anchor: at,
        })),
        _ => Some(Cue::Dismiss),
    }
}

/// Whether the tooltip a cue shows counts as opened by the pointer. `focused` holds the button whose focus tooltip shows: the pointer
/// arriving on that same button does not turn it into a pointer tooltip (WCAG 1.4.13).
pub fn opened_by_pointer(focused: &mut Option<TipTarget>, cue: &Cue) -> bool {
    match cue {
        Cue::Over(t) if focused.as_ref() == Some(t) => false,
        Cue::Focus(t) => {
            *focused = Some(t.clone());
            false
        }
        _ => {
            *focused = None;
            matches!(cue, Cue::Over(_))
        }
    }
}

/// Where the element is; `None` when it is off the page or not drawn.
fn place_of(el: &web_sys::Element) -> Option<Rect> {
    let r = el.get_bounding_client_rect();
    (el.is_connected() && r.width() > 0.0).then(|| Rect {
        x: r.x(),
        y: r.y(),
        w: r.width(),
        h: r.height(),
    })
}

/// Look after the button `el` of the tooltip shown for `target`, and report to `send` when it moves; until the interval is dropped.
pub fn follow(
    el: web_sys::Element,
    target: TipTarget,
    by_pointer: bool,
    send: impl Fn(Cue) + 'static,
) -> Interval {
    let was = RefCell::new(Some(target));
    Interval::new(LOOK, move || {
        let cue = was
            .borrow()
            .as_ref()
            .and_then(|t| cue_after_move(t, place_of(&el), by_pointer));
        let Some(cue) = cue else { return };
        *was.borrow_mut() = match &cue {
            Cue::Focus(t) => Some(t.clone()),
            _ => None,
        };
        send(cue);
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    // Closest test: `a_tooltip_from_the_keyboard_stays_when_the_pointer_moves_elsewhere` (tip_target_tests.rs); it is about what the person
    // does, this one about a button that the page moves.
    #[test]
    fn a_tooltip_goes_with_the_button_that_has_the_focus_and_leaves_one_the_pointer_was_on() {
        let at = |x, y| Rect {
            x,
            y,
            w: 30.0,
            h: 30.0,
        };
        let was = TipTarget {
            text: "Move".into(),
            hint: String::new(),
            anchor: at(10.0, 20.0),
        };
        for by_pointer in [true, false] {
            assert_eq!(
                cue_after_move(&was, Some(at(10.4, 20.0)), by_pointer),
                None,
                "it rests"
            );
            assert_eq!(cue_after_move(&was, None, by_pointer), Some(Cue::Dismiss));
        }
        let moved = TipTarget {
            anchor: at(10.0, 60.0),
            ..was.clone()
        };
        assert_eq!(
            cue_after_move(&was, Some(at(10.0, 60.0)), false),
            Some(Cue::Focus(moved))
        );
        assert_eq!(
            cue_after_move(&was, Some(at(10.0, 60.0)), true),
            Some(Cue::Dismiss)
        );
        assert_eq!(
            cue_after_move(&was, Some(at(40.0, 20.0)), true),
            Some(Cue::Dismiss),
            "sideways too"
        );
    }
}
