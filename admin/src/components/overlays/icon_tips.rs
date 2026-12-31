//! The tooltip of every icon-only button (issue #511): hover or keyboard focus shows the button's `aria-label` below it (or above it
//! when there is no room below), Escape, a click or scrolling removes it, and the pointer can move onto it. One component, mounted once in the
//! shell, serves every page: a button needs only its `icon-btn` class and its `aria-label` (`crates/arch/tests/icon_buttons.rs` checks both).
//! A phone has no pointer that rests, so a tap shows none; the keyboard focus still does.

use super::placement::Align;
use super::popover::Tooltip;
use super::Rect;
use crate::platform::media::window_width;
use crate::platform::tip_target::{use_tip_cues, Cue, TipTarget};
use dioxus::prelude::*;

/// Up to this window width (a phone) the pointer shows no tooltip.
const PHONE: u32 = 600;

/// The tooltip being shown: what it says and where its button is.
#[derive(Clone, PartialEq, Debug)]
struct Shown {
    text: String,
    hint: String,
    anchor: Rect,
    /// Whether the pointer opened it; one the keyboard focus opened stays until the focus leaves (WCAG 1.4.13).
    by_pointer: bool,
}

impl Shown {
    fn new(t: TipTarget, by_pointer: bool) -> Self {
        Shown {
            text: t.text,
            hint: t.hint,
            anchor: t.anchor,
            by_pointer,
        }
    }
}

/// What is shown after the pointer left the tooltip: a tooltip the pointer opened goes, one the keyboard focus opened stays.
fn after_pointer_leaves(shown: Option<Shown>) -> Option<Shown> {
    shown.filter(|s| !s.by_pointer)
}

/// The tooltip after a cue: what is shown next (`None`: nothing).
/// `current` is what shows now: the pointer reaching the button whose focus tooltip shows changes nothing (it stays a focus tooltip).
fn after(cue: Cue, phone: bool, current: Option<&Shown>) -> Option<Option<Shown>> {
    match cue {
        Cue::Over(_) if phone => None,
        Cue::Over(t)
            if current
                .is_some_and(|s| !s.by_pointer && s.text == t.text && s.anchor == t.anchor) =>
        {
            None
        }
        Cue::Over(t) => Some(Some(Shown::new(t, true))),
        Cue::Focus(t) => Some(Some(Shown::new(t, false))),
        Cue::Away | Cue::Dismiss => Some(None),
    }
}

/// Which edge of its button the tooltip lines up with: a button in the left third of the window gets a tooltip that starts at its left
/// edge, one in the right third a tooltip that ends at its right edge, so the tooltip stays over the card or the header the button is in.
fn side(anchor: Rect, width: f64) -> Align {
    let middle = anchor.x + anchor.w / 2.0;
    if middle < width / 3.0 {
        Align::Start
    } else if middle > width * 2.0 / 3.0 {
        Align::End
    } else {
        Align::Center
    }
}

/// The tooltip of the icon-only buttons; draws nothing until a button asks for one.
#[component]
pub fn IconTips() -> Element {
    let mut shown = use_signal(|| None::<Shown>);
    use_tip_cues(move || {
        move |cue: Cue| {
            let now = shown.peek().clone();
            if let Some(next) = after(cue, window_width() <= PHONE, now.as_ref()) {
                if *shown.peek() != next {
                    shown.set(next);
                }
            }
        }
    });
    let Some(tip) = shown.read().clone() else {
        return rsx! {};
    };
    let (id, anchor, width) = ("icon-tooltip", tip.anchor, window_width() as f64);
    rsx! {
        // A list of one: only in a list does a new key make a new tooltip, which is measured and placed anew. Outside a list the key means
        // nothing, and the tooltip stayed where the one before it was.
        for tip in [tip] {
            Tooltip {
                key: "{tip.text}-{tip.hint}-{tip.anchor.x}-{tip.anchor.y}",
                id, text: tip.text, hint: tip.hint, anchor, below: true,
                align_start: side(anchor, width) == Align::Start, align_end: side(anchor, width) == Align::End,
                on_enter: move |_| {}, on_leave: move |_| {
                    let next = after_pointer_leaves(shown.peek().clone());
                    if *shown.peek() != next {
                        shown.set(next);
                    }
                },
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn target(text: &str) -> TipTarget {
        TipTarget {
            text: text.into(),
            hint: String::new(),
            anchor: Rect::default(),
        }
    }

    // Closest test: the one below (what a cue does); this one is what the shown tooltip carries from its button.
    #[test]
    fn a_tooltip_carries_the_hint_of_its_button_and_a_button_without_one_has_none() {
        let hinted = TipTarget {
            hint: "Drag to move.".into(),
            ..target("Move Title")
        };
        let shown = after(Cue::Focus(hinted), false, None)
            .flatten()
            .map(|s| (s.text, s.hint));
        assert_eq!(shown, Some(("Move Title".into(), "Drag to move.".into())));
        let plain = after(Cue::Over(target("Close")), false, None)
            .flatten()
            .map(|s| s.hint);
        assert_eq!(plain, Some(String::new()));
    }

    #[test]
    fn a_cue_shows_removes_or_keeps_the_tooltip() {
        let shown = |c, phone| after(c, phone, None).map(|o| o.map(|s| s.text));
        assert_eq!(
            shown(Cue::Over(target("Close")), false),
            Some(Some("Close".into()))
        );
        assert_eq!(
            shown(Cue::Focus(target("Close")), true),
            Some(Some("Close".into())),
            "the keyboard works on a phone"
        );
        assert_eq!(
            shown(Cue::Over(target("Close")), true),
            None,
            "a tap shows none"
        );
        assert_eq!(shown(Cue::Away, false), Some(None));
        assert_eq!(shown(Cue::Dismiss, true), Some(None));
    }

    // Closest test: the one above (what a cue does); this one is about the pointer leaving the tooltip itself.
    #[test]
    fn the_pointer_leaving_closes_only_a_tooltip_the_pointer_opened() {
        let shown = |c| after(c, false, None).flatten();
        let left = |c| after_pointer_leaves(shown(c)).map(|s| s.text);
        assert_eq!(left(Cue::Over(target("Close"))), None);
        assert_eq!(left(Cue::Focus(target("Close"))), Some("Close".into()));
        assert_eq!(after_pointer_leaves(None), None);
    }

    // Closest test: the one above; it is about the pointer leaving, this one about the pointer arriving on the button of a focus tooltip.
    #[test]
    fn the_pointer_reaching_the_button_of_a_focus_tooltip_keeps_it_a_focus_tooltip() {
        let focused = after(Cue::Focus(target("Close")), false, None).flatten();
        assert_eq!(
            after(Cue::Over(target("Close")), false, focused.as_ref()),
            None
        );
        let kept = focused.clone().filter(|s| !s.by_pointer);
        assert_eq!(
            after_pointer_leaves(kept).map(|s| s.text),
            Some("Close".into())
        );
        let other = after(Cue::Over(target("Save")), false, focused.as_ref()).flatten();
        assert_eq!(
            other.map(|s| s.by_pointer),
            Some(true),
            "another button gets a pointer tooltip"
        );
    }

    // Closest test: the one above (what a cue does); this one is about where the tooltip goes.
    #[test]
    fn a_tooltip_lines_up_with_the_edge_of_its_button_that_is_near_the_edge_of_the_window() {
        let at = |x| Rect {
            x,
            y: 10.0,
            w: 28.0,
            h: 28.0,
        };
        assert_eq!(side(at(10.0), 1440.0), Align::Start);
        assert_eq!(side(at(700.0), 1440.0), Align::Center);
        assert_eq!(side(at(1380.0), 1440.0), Align::End);
    }

    // Closest test: `the_pointer_leaving_closes_only_a_tooltip_the_pointer_opened`; it is about the one step, this one about the whole
    // sequence: the keyboard shows it, the pointer goes onto the tooltip and off it again.
    #[test]
    fn leaving_the_tooltip_keeps_one_that_the_keyboard_showed() {
        use crate::platform::tip_target::cue_for;
        let focus = target("Close");
        let mut shown = after(Cue::Focus(focus.clone()), false, None).flatten();
        assert!(
            cue_for("mouseover", "", None, true, false, false).is_none(),
            "onto the tooltip"
        );
        shown = after_pointer_leaves(shown);
        assert_eq!(shown.as_ref().map(|s| s.text.as_str()), Some("Close"));
        assert!(
            cue_for(
                "mouseover",
                "",
                None,
                false,
                false,
                shown.as_ref().is_some_and(|s| s.by_pointer)
            )
            .is_none(),
            "then onto the page: no wait starts"
        );
    }
}
