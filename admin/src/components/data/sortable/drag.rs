//! Picking an item up, moving it and letting it go, with the pointer (mouse, pen and finger alike) or the keyboard (issue #490).
//! The handlers are made by [`Sortable`]; a page puts them on a handle, a row or a header cell.

use super::math::{edge_speed, gap_step, moved, slot_at, snap_shift};
use super::state::{Dropped, Held, Pending, Sortable, Start};
use crate::i18n::{isolate, t};
use crate::platform::{focus::focus, pointer::capture, sorting};
use dioxus::html::input_data::MouseButton;
use dioxus::prelude::*;
use gloo_timers::future::TimeoutFuture;

/// How far a pointer moves before a press that waits for it picks the item up, in pixels.
const DISTANCE: f64 = 4.0;
/// How long a finger rests before it picks a row up, in milliseconds, and how far it may drift (more is a scroll).
const REST_MS: u32 = 450;
const DRIFT: f64 = 10.0;

impl Sortable {
    /// The classes an item takes while the list is in use: the one held, and the one the drop line is drawn beside (before it when the
    /// item comes from further down, after it when it comes from further up).
    pub fn item_class(&self, id: &str) -> &'static str {
        let held = self.held.read();
        let Some(h) = held.as_ref() else { return "" };
        if h.id == id {
            return if h.keyboard {
                "sort-held sort-keys"
            } else {
                "sort-held"
            };
        }
        match self.cfg.ids.get(h.to) {
            Some(target) if target == id && h.to < h.from => "sort-drop-before",
            Some(target) if target == id && h.to > h.from => "sort-drop-after",
            _ => "",
        }
    }

    /// The style of an item: how far the held one is from its place, or how far another one steps aside to leave a gap where the held one
    /// would land (the rows between the place it came from and the place it would take move by its size).
    pub fn item_style(&self, id: &str) -> Option<String> {
        let held = self.held.read();
        let h = held.as_ref().filter(|h| !h.keyboard)?;
        if h.id == id {
            return Some(format!("--sort-shift:{}px", h.shift()));
        }
        let step = gap_step(h.from, h.to, h.home.1 - h.home.0, self.place_of(id)?);
        (step != 0.0).then(|| format!("--sort-gap:{step}px"))
    }

    pub(super) fn begin(&self, id: &str, pointer: f64, keyboard: bool) {
        let (Some(at), mut held) = (self.place_of(id), self.held) else {
            return;
        };
        let spans = sorting::spans(&self.cfg.prefix, &self.cfg.ids, self.vertical());
        held.set(Some(Held {
            id: id.to_string(),
            from: at,
            to: at,
            pointer,
            start: pointer,
            scrolled: 0.0,
            home: spans.get(at).copied().flatten().unwrap_or_default(),
            snap: 0.0,
            keyboard,
        }));
        self.say(t!(
            "components-sortable-picked-up",
            name = isolate(&self.name_of(at)),
            position = at + 1,
            total = self.cfg.ids.len()
        ));
        if !keyboard {
            sorting::hold_page(true);
            self.autoscroll();
        }
    }

    fn follow(&self, pointer: f64, scrolled: f64) {
        let mut held = self.held;
        let Some(mut h) = held.peek().clone() else {
            return;
        };
        h.pointer = pointer;
        h.scrolled += scrolled;
        let spans = sorting::spans(&self.cfg.prefix, &self.cfg.ids, self.vertical());
        let to = slot_at(&spans, h.from, pointer, self.cfg.locked);
        if to != h.to {
            self.say(t!(
                "components-sortable-moved",
                name = isolate(&self.name_of(h.from)),
                position = to + 1,
                total = self.cfg.ids.len()
            ));
        }
        h.to = to;
        // The held item is drawn in the gap the others leave, and the drop line runs along the gap's edge.
        h.snap = snap_shift(&spans, h.from, to);
        held.set(Some(h));
    }

    /// Scroll the list while the item is held near its edge, every 16 ms, until it is let go.
    fn autoscroll(&self) {
        let me = self.clone();
        spawn(async move {
            loop {
                TimeoutFuture::new(16).await;
                let Some(h) = me.held.peek().clone().filter(|h| !h.keyboard) else {
                    break;
                };
                let item = me.element_of(&h.id);
                let (lo, hi) = sorting::view_edges(&item, me.vertical());
                let step = edge_speed(h.pointer, lo, hi);
                if step != 0.0 {
                    let did = sorting::scroll_by(&item, me.vertical(), step);
                    if did != 0.0 {
                        me.follow(h.pointer, did);
                    }
                }
            }
        });
    }

    /// Let the item go: where it is (`commit`), or back where it was. The handle gets the keyboard focus back.
    pub fn finish(&self, commit: bool) {
        self.release(commit, true);
    }

    /// The focus left the handle of an item held with the keys: it goes back, and the focus stays where the person put it.
    pub fn finish_blurred(&self) {
        self.release(false, false);
    }

    fn release(&self, commit: bool, refocus: bool) {
        let mut held = self.held;
        let Some(h) = held.peek().clone() else { return };
        held.set(None);
        sorting::hold_page(false);
        if !h.keyboard {
            let mut quiet = self.quiet;
            quiet.set(true);
            spawn(async move {
                TimeoutFuture::new(150).await;
                quiet.set(false);
            });
        }
        // The row is drawn again in its new place, which takes the keyboard focus with it: the handle gets it back.
        if refocus {
            let handle = self.handle_of(&h.id);
            spawn(async move {
                TimeoutFuture::new(60).await;
                focus(&handle);
            });
        }
        let name = self.name_of(h.from);
        let total = self.cfg.ids.len();
        match moved(&self.cfg.ids, &h.id, h.to).filter(|_| commit) {
            Some(order) => {
                self.say(t!(
                    "components-sortable-dropped",
                    name = isolate(&name),
                    position = h.to + 1,
                    total = total
                ));
                self.cfg.on_drop.call(Dropped {
                    id: h.id,
                    to: h.to,
                    order,
                });
            }
            None => self.say(t!(
                "components-sortable-cancelled",
                name = isolate(&name),
                position = h.from + 1,
                total = total
            )),
        }
    }

    /// The press of a pointer on the item `id`; `element` is what takes the pointer once the item is held.
    pub fn on_down(
        &self,
        id: String,
        element: String,
        how: Start,
    ) -> impl FnMut(PointerEvent) + 'static {
        let me = self.clone();
        move |e: PointerEvent| {
            let main = matches!(e.trigger_button(), None | Some(MouseButton::Primary));
            let touch = e.pointer_type() == "touch";
            // A finger drags a header after a rest too: a move of it is a scroll of the table.
            let how = if touch && how == Start::Distance {
                Start::LongPress
            } else {
                how
            };
            let free = me.place_of(&id).is_some_and(|at| at >= me.cfg.locked);
            if !main || !e.is_primary() || !free || (how == Start::LongPress && !touch) {
                return;
            }
            e.stop_propagation();
            if how == Start::Now {
                // A mouse press must not start a selection of text, so the focus is put on the handle by hand.
                e.prevent_default();
                capture(&element, e.pointer_id());
                focus(&element);
                me.begin(&id, me.along(&e), false);
                return;
            }
            me.wait_for_pick(&id, &element, how, &e);
        }
    }

    /// A press that does not pick the item up at once: it is remembered, and a rest picks the item up when `how` is a long press.
    fn wait_for_pick(&self, id: &str, element: &str, how: Start, e: &PointerEvent) {
        let at = e.client_coordinates();
        let pending = Pending {
            id: id.to_string(),
            x: at.x,
            y: at.y,
            pointer: e.pointer_id(),
            element: element.to_string(),
            how,
        };
        let mut slot = self.pending;
        slot.set(Some(pending.clone()));
        if how == Start::LongPress {
            let (me, pos) = (self.clone(), self.along(e));
            spawn(async move {
                TimeoutFuture::new(REST_MS).await;
                if me.pending.peek().as_ref() == Some(&pending) {
                    let mut slot = me.pending;
                    slot.set(None);
                    capture(&pending.element, pending.pointer);
                    me.begin(&pending.id, pos, false);
                }
            });
        }
    }

    /// The pointer moves: it carries the item held, or it has gone far enough to pick up the item it pressed.
    pub fn on_move(&self) -> impl FnMut(PointerEvent) + 'static {
        let me = self.clone();
        move |e: PointerEvent| {
            let pos = me.along(&e);
            if me.held.peek().is_some() {
                e.prevent_default();
                me.follow(pos, 0.0);
                return;
            }
            let Some(p) = me.pending.peek().clone() else {
                return;
            };
            let at = e.client_coordinates();
            let far = (at.x - p.x).hypot(at.y - p.y);
            let mut slot = me.pending;
            // A press let go outside the item sends it no `pointerup`: a move with no button down (or of another pointer) ends the wait.
            if e.held_buttons().is_empty() || e.pointer_id() != p.pointer {
                return slot.set(None);
            }
            match p.how {
                Start::Distance if far >= DISTANCE => {
                    slot.set(None);
                    capture(&p.element, p.pointer);
                    me.begin(&p.id, pos, false);
                }
                Start::LongPress if far > DRIFT => slot.set(None),
                _ => {}
            }
        }
    }

    /// The pointer is let go: the item lands, or the press was only a click.
    pub fn on_up(&self) -> impl FnMut(PointerEvent) + 'static {
        let me = self.clone();
        move |_| {
            me.pending.clone().set(None);
            me.finish(true);
        }
    }

    /// The browser took the pointer back (a scroll began, the window lost it): the item goes back.
    pub fn on_cancel(&self) -> impl FnMut(PointerEvent) + 'static {
        let me = self.clone();
        move |_| {
            me.pending.clone().set(None);
            me.finish(false);
        }
    }
}
