//! What the pointer does to the tooltip of an icon-only button (issues #511, #1177), as pure functions the tests run without a browser:
//! whether an event may name a button, what happens to the wait after the pointer left, and which focus belongs to a press.

use super::tip_follow::opened_by_pointer;
use super::tip_target::{cue_for, Cue, TipTarget};
use std::cell::Cell;

/// How long after the pointer was let go a focus still comes from that press, in milliseconds.
const AFTER_PRESS: f64 = 500.0;

/// What an event does to the wait that runs after the pointer left every button.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WaitStep {
    /// The event says nothing about it: the wait runs on.
    Leave,
    /// The wait ends: another cue took over, or the pointer is on the tooltip.
    Cancel,
    /// The wait starts (again).
    Start,
}

/// The wait after an event of `kind` that gave `cue`. Only a cue or a `mouseover` on the tooltip itself ends the wait: the browser repeats
/// a `mouseover` at the same place when the page changes under a pointer that rests, and that must not keep the tooltip of the button the
/// pointer left.
pub fn wait_step(kind: &str, on_tip: bool, cue: Option<&Cue>) -> WaitStep {
    match cue {
        Some(Cue::Away) => WaitStep::Start,
        Some(_) => WaitStep::Cancel,
        None if kind == "mouseover" && on_tip => WaitStep::Cancel,
        None => WaitStep::Leave,
    }
}

/// Whether an event of `kind` may name a button for a tooltip. A `mouseover` that follows a touch (the browser sends one after a tap, at
/// any width) shows none, nor does one from a pointer that rests; the keyboard focus is not affected.
pub fn pointer_may_show(kind: &str, touch: bool, resting: bool) -> bool {
    kind != "mouseover" || !(touch || resting)
}

/// Whether the pointer really moved: `now` is where an event put it, `last` where the one before did (it is set to `now`). The browser
/// repeats a `mouseover` at the same place when the page changes under a pointer that rests (a dialog closes, a list loads); that is
/// no wish for a tooltip, and the tooltip it would show could cover what the next click aims at.
pub fn moved(last: &Cell<Option<(i32, i32)>>, now: (i32, i32)) -> bool {
    last.replace(Some(now)) != Some(now)
}

/// Whether a focus that comes at `now` belongs to a press: the pointer is still down (`released` is infinite) or was let go less than
/// [`AFTER_PRESS`] ago. The page itself sets such a focus (on a handle after a drop), whatever the browser draws around it.
pub fn from_press(released: f64, now: f64) -> bool {
    now - released < AFTER_PRESS
}

/// What the listener remembers between events.
#[derive(Debug, Clone, PartialEq)]
pub struct State {
    /// Where the last mouse event put the pointer.
    pub last: Cell<Option<(i32, i32)>>,
    /// When the pointer was let go (infinite while it is down, negative infinite after a key).
    pub released: f64,
    /// Whether the last pointer was a finger.
    pub touch: bool,
    /// Whether the tooltip that shows came from the pointer.
    pub by_pointer: bool,
    /// The button whose focus tooltip shows.
    pub focused: Option<TipTarget>,
}

impl Default for State {
    fn default() -> Self {
        State {
            last: Cell::new(None),
            released: f64::NEG_INFINITY,
            touch: false,
            by_pointer: false,
            focused: None,
        }
    }
}

/// One event, reduced to what the decision needs (the listener reads these from the browser).
#[derive(Debug, Clone, Copy, Default)]
pub struct Ev<'a> {
    pub kind: &'a str,
    pub key: &'a str,
    /// Where a mouse event is, except a `pointerover`: that one comes first at the same place as the `mouseover`.
    pub pos: Option<(i32, i32)>,
    /// `pointerType` of a `pointerdown` or `pointerover`.
    pub pointer_type: Option<&'a str>,
    pub time: f64,
    pub on_tip: bool,
    /// The button under the event matches `:focus-visible`.
    pub focus_visible: bool,
}

/// What an event does: the cue (if any) and what happens to the wait.
#[derive(Debug, Clone, PartialEq)]
pub struct Step {
    pub cue: Option<Cue>,
    pub wait: WaitStep,
}

/// The whole decision for one event: `state` and the event go in, the new state, the cue and the wait step come out. `hit` is the button
/// under the event. The listener only reads the browser and carries the result out, so tests run a sequence of events with no browser.
pub fn step(state: &mut State, ev: &Ev, hit: Option<TipTarget>) -> Step {
    match ev.kind {
        "pointerdown" => state.released = f64::INFINITY,
        "pointerup" | "pointercancel" => state.released = ev.time,
        "keydown" => state.released = f64::NEG_INFINITY,
        _ => {}
    }
    if matches!(ev.kind, "pointerdown" | "pointerover") {
        state.touch = ev.pointer_type == Some("touch");
    }
    let resting = ev.pos.is_some_and(|p| !moved(&state.last, p));
    let hit = hit.filter(|_| pointer_may_show(ev.kind, state.touch, resting));
    let visible = !from_press(state.released, ev.time) && hit.is_some() && ev.focus_visible;
    let cue = cue_for(ev.kind, ev.key, hit, ev.on_tip, visible, state.by_pointer);
    let wait = wait_step(ev.kind, ev.on_tip, cue.as_ref());
    if let Some(cue) = &cue {
        state.by_pointer = opened_by_pointer(&mut state.focused, cue);
    }
    Step { cue, wait }
}

#[cfg(test)]
#[path = "tip_pointer_tests.rs"]
mod tests;
