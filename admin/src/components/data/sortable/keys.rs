//! The keyboard on the handle of a sortable item (issue #490): Space picks the item up and drops it, the arrow keys move it, Home and
//! End send it to the ends, Escape puts it back.

use super::math::stepped;
use super::state::{Held, Sortable};
use crate::i18n::{isolate, t};
use crate::platform::events::keep_key;
use crate::platform::language::is_rtl;
use dioxus::prelude::*;

impl Sortable {
    /// The keys on the handle of item `id`: Space picks it up and drops it, the arrow keys move it, Home and End send it to the ends,
    /// Escape puts it back. A key that is not one of these goes on to the page.
    pub fn on_key(&self, id: String) -> impl FnMut(KeyboardEvent) + 'static {
        let me = self.clone();
        move |e: KeyboardEvent| {
            let key = e.key().to_string();
            let held = me.held.peek().clone().filter(|h| h.keyboard && h.id == id);
            let Some(h) = held else {
                if key == " " && me.place_of(&id).is_some() {
                    e.prevent_default();
                    keep_key(&e);
                    me.begin(&id, 0.0, true);
                }
                return;
            };
            keep_key(&e);
            let last = me.cfg.ids.len().saturating_sub(1);
            let to = match key.as_str() {
                " " => {
                    e.prevent_default();
                    return me.finish(true);
                }
                "Escape" => return me.finish(false),
                "Home" => me.cfg.locked.min(last),
                "End" => last,
                other => match me.step_of(other) {
                    Some(step) => stepped(h.to, step, me.cfg.ids.len(), me.cfg.locked),
                    None => return,
                },
            };
            e.prevent_default();
            me.go_to(h, to);
        }
    }

    /// The step of an arrow key along the axis: the keys that point to the start go back (the right way is the start in a language
    /// that is written from right to left).
    fn step_of(&self, key: &str) -> Option<i32> {
        let (up_down, step) = match key {
            "ArrowUp" => (true, -1),
            "ArrowDown" => (true, 1),
            "ArrowLeft" => (false, -1),
            "ArrowRight" => (false, 1),
            _ => return None,
        };
        let vertical = self.vertical();
        if up_down != vertical {
            return None;
        }
        Some(if !vertical && is_rtl() { -step } else { step })
    }

    /// Move the item held with the keyboard to the place `to` and say so.
    fn go_to(&self, mut h: Held, to: usize) {
        if to == h.to {
            return;
        }
        h.to = to;
        self.say(t!(
            "components-sortable-moved",
            name = isolate(&self.name_of(h.from)),
            position = to + 1,
            total = self.cfg.ids.len()
        ));
        let mut held = self.held;
        held.set(Some(h));
    }
}
