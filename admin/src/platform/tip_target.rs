//! Watching for the icon-only buttons of the page (issue #511): which one the pointer is on or the keyboard focus is on, and when the
//! tooltip of it must go. One set of listeners on the document serves every page, so no button wires a tooltip of its own; the
//! component `IconTips` draws what this module reports.
//!
//! The text of a tooltip is the `aria-label` of the button (a button whose name is its tooltip says the same to every person); its
//! `aria-description`, when it has one, is a second line (issue #1026: how to move a row by keyboard is told nowhere else to sighted people).
//! A short wait after the pointer left lets it reach the tooltip (WCAG 2.2 SC 1.4.13 "hoverable").

use super::measure::Rect;
use super::tip_follow::follow;
use super::tip_pointer::{step, Ev, State, Step, WaitStep};
use dioxus::prelude::{use_drop, use_hook};
use gloo_timers::callback::Timeout;
use std::cell::RefCell;
use std::rc::Rc;
use wasm_bindgen::closure::Closure;
use wasm_bindgen::JsCast;

/// What an icon-only button or link is: an element with one of these classes and a label (the selector names no tag, so a link counts).
/// `icon-tip` marks a button that has a look of its own (a chip's remove button, the clear button of a field) and needs only the tooltip.
const TARGET: &str = ".icon-btn[aria-label], .icon-tip[aria-label]";

/// How long the tooltip waits after the pointer left, so the pointer can reach it (milliseconds).
const LINGER: u32 = 160;

/// The events the listeners take; `scroll` is taken in the capture phase, as it does not bubble. A press is `pointerdown`: a drag handle
/// refuses the default of its press, and the browser then sends no `mousedown`.
const EVENTS: [&str; 10] = [
    "mouseover",
    "pointerover",
    "mousemove",
    "focusin",
    "focusout",
    "pointerdown",
    "pointerup",
    "pointercancel",
    "keydown",
    "scroll",
];

/// An icon-only button the tooltip is for: what it says and where the button is.
#[derive(Clone, Debug, PartialEq)]
pub struct TipTarget {
    pub text: String,
    /// The second line: what the button's `aria-description` says (how to use it); empty when it has none.
    pub hint: String,
    pub anchor: Rect,
}

/// What the page is to do with its tooltip.
#[derive(Clone, Debug, PartialEq)]
pub enum Cue {
    /// The pointer came onto a button: show its tooltip.
    Over(TipTarget),
    /// The keyboard focus came onto a button (shown by the keyboard, not by a click): show its tooltip.
    Focus(TipTarget),
    /// The pointer has been away from every button and from the tooltip for a moment: remove it.
    Away,
    /// Remove it now: focus left, a click, Escape or scrolling.
    Dismiss,
}

/// What an event is for, from its kind and what it hit. `hit` is the button under the event, `on_tip` is set when the event is on the
/// tooltip itself (it then keeps it), `visible` when the focus ring shows (keyboard focus), `by_pointer` when the tooltip now shown
/// came from the pointer (a tooltip from the keyboard stays until the focus leaves, WCAG 1.4.13, whatever the pointer does).
pub fn cue_for(
    kind: &str,
    key: &str,
    hit: Option<TipTarget>,
    on_tip: bool,
    visible: bool,
    by_pointer: bool,
) -> Option<Cue> {
    match kind {
        "mouseover" if on_tip => None,
        "mouseover" => hit.map(Cue::Over).or(by_pointer.then_some(Cue::Away)),
        "focusin" => Some(hit.filter(|_| visible).map_or(Cue::Dismiss, Cue::Focus)),
        "focusout" | "pointerdown" | "scroll" => Some(Cue::Dismiss),
        "keydown" => (key == "Escape").then_some(Cue::Dismiss),
        _ => None,
    }
}

/// The label with the keys that work the button too (its `aria-keyshortcuts`): "Hide menu ([)", "Save menu (Ctrl+S or ⌘S)". Sighted
/// people find a shortcut here and nowhere else, since the native title that used to tell it is gone.
pub fn with_keys(label: &str, keys: &str) -> String {
    let shown: Vec<String> = keys
        .split_whitespace()
        .map(|k| match k.strip_prefix("Meta+") {
            Some(rest) => format!("⌘{rest}"),
            None => k.replace("Control+", "Ctrl+"),
        })
        .collect();
    if shown.is_empty() {
        label.to_string()
    } else {
        format!("{label} ({})", shown.join(" or "))
    }
}

/// The button an event hit (the element or what it sits in), with its label and box.
fn target_of(el: &web_sys::Element) -> Option<(web_sys::Element, TipTarget)> {
    let button = el.closest(TARGET).ok().flatten()?;
    let label = button.get_attribute("aria-label")?;
    let text = with_keys(
        &label,
        &button
            .get_attribute("aria-keyshortcuts")
            .unwrap_or_default(),
    );
    let r = button.get_bounding_client_rect();
    let anchor = Rect {
        x: r.x(),
        y: r.y(),
        w: r.width(),
        h: r.height(),
    };
    let hint = button
        .get_attribute("aria-description")
        .map(|h| h.trim().to_string())
        .unwrap_or_default();
    (!label.trim().is_empty()).then_some((button, TipTarget { text, hint, anchor }))
}

/// A listener that may be called again while it runs (a cue can move the focus, which sends the next event at once): `Fn`, not `FnMut`.
type Handler = Closure<dyn Fn(web_sys::Event)>;

type Wait = Rc<RefCell<Option<Timeout>>>;

/// The listeners on the document. [`TipListener::remove`] takes them away and cancels a wait that runs.
pub struct TipListener {
    closure: Handler,
    waiting: Wait,
}

impl std::fmt::Debug for TipListener {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TipListener").finish_non_exhaustive()
    }
}

/// Read one event from the browser and decide what it does ([`step`] holds the rules).
fn read(e: &web_sys::Event, state: &mut State) -> (Step, Option<web_sys::Element>) {
    let kind = e.type_();
    let pointer_type = matches!(kind.as_str(), "pointerdown" | "pointerover")
        .then(|| js_sys::Reflect::get(e, &"pointerType".into()).ok())
        .flatten()
        .and_then(|k| k.as_string());
    // A `pointerover` is a `MouseEvent` too and comes first at the place of the `mouseover`: it does not name the place.
    let pos = e
        .dyn_ref::<web_sys::MouseEvent>()
        .filter(|_| kind != "pointerover")
        .map(|m| (m.client_x(), m.client_y()));
    let el = e
        .target()
        .and_then(|t| t.dyn_into::<web_sys::Element>().ok());
    let found = el.as_ref().and_then(target_of);
    let on_tip = el
        .as_ref()
        .is_some_and(|el| el.closest("[role=tooltip]").ok().flatten().is_some());
    let key = e
        .dyn_ref::<web_sys::KeyboardEvent>()
        .map(web_sys::KeyboardEvent::key)
        .unwrap_or_default();
    let ev = Ev {
        kind: &kind,
        key: &key,
        pos,
        pointer_type: pointer_type.as_deref(),
        time: e.time_stamp(),
        on_tip,
        focus_visible: found
            .as_ref()
            .is_some_and(|(b, _)| b.matches(":focus-visible").unwrap_or(false)),
    };
    let (button, hit) = found.unzip();
    (step(state, &ev, hit), button)
}

/// Take the listeners that were added away again (a closure dropped while the document still holds it would be called after its drop).
fn remove_all(document: &web_sys::Document, closure: &Handler, kinds: &[&str]) {
    for kind in kinds {
        let _ = document.remove_event_listener_with_callback_and_bool(
            kind,
            closure.as_ref().unchecked_ref(),
            true,
        );
    }
}

/// Hand a cue to the receiver; a cue that arrives while the receiver is still busy with another is dropped (the next event repeats it).
fn send(f: &Rc<RefCell<impl FnMut(Cue)>>, cue: Cue) {
    if let Ok(mut receive) = f.try_borrow_mut() {
        receive(cue);
    }
}

/// Listen on the document and report cues to `f`. The wait after the pointer left runs here, so `f` gets `Away` only once the pointer has
/// stayed away. None when there is no document (or a listener could not be added: then none stays).
pub fn on_tip_cue(mut f: impl FnMut(Cue) + 'static) -> Option<TipListener> {
    let waiting: Wait = Rc::default();
    let wait = Rc::downgrade(&waiting);
    let state = RefCell::new(State::default());
    // Looks after the button of the tooltip that shows; a new cue replaces it.
    let following = RefCell::new(None);
    let f = Rc::new(RefCell::new(move |c: Cue| f(c)));
    let closure: Handler = Closure::new({
        let waiting = Rc::downgrade(&waiting);
        move |e: web_sys::Event| {
            let Some(waiting) = waiting.upgrade() else {
                return;
            };
            let mut state = state.borrow_mut();
            let (Step { cue, wait: step }, button) = read(&e, &mut state);
            if step != WaitStep::Leave {
                waiting.borrow_mut().take();
            }
            let Some(cue) = cue else {
                return;
            };
            let by_pointer = state.by_pointer;
            drop(state);
            following.replace(match (&cue, button) {
                (Cue::Over(t) | Cue::Focus(t), Some(el)) => {
                    let f = f.clone();
                    let tell = move |c| send(&f, c);
                    Some(follow(el, t.clone(), by_pointer, tell))
                }
                _ => None,
            });
            if cue == Cue::Away {
                let f = f.clone();
                let mine = wait.clone();
                *waiting.borrow_mut() = Some(Timeout::new(LINGER, move || {
                    if let Some(w) = mine.upgrade() {
                        w.borrow_mut().take();
                    }
                    send(&f, Cue::Away);
                }));
            } else {
                send(&f, cue);
            }
        }
    });
    let document = web_sys::window()?.document()?;
    for (i, kind) in EVENTS.iter().enumerate() {
        let added = document.add_event_listener_with_callback_and_bool(
            kind,
            closure.as_ref().unchecked_ref(),
            true,
        );
        if added.is_err() {
            remove_all(&document, &closure, &EVENTS[..i]);
            return None;
        }
    }
    Some(TipListener { closure, waiting })
}

impl TipListener {
    /// Stop listening and cancel the wait that runs.
    pub fn remove(self) {
        self.waiting.borrow_mut().take();
        if let Some(document) = web_sys::window().and_then(|w| w.document()) {
            remove_all(&document, &self.closure, &EVENTS);
        }
    }
}

/// Report the cues of the page to `f` while the component that calls this is on the page.
pub fn use_tip_cues<F: FnMut(Cue) + 'static>(make: impl FnOnce() -> F) {
    let listener = use_hook(move || Rc::new(RefCell::new(on_tip_cue(make()))));
    use_drop(move || {
        if let Some(l) = listener.borrow_mut().take() {
            l.remove();
        }
    });
}

#[cfg(test)]
#[path = "tip_target_tests.rs"]
mod tests;
