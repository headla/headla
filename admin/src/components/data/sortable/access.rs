//! What a sortable list says of itself: its axis, the place and the name of an item, the element ids and the words for a screen reader.

use super::state::{Axis, Sortable};
use dioxus::prelude::*;

impl Sortable {
    pub(super) fn vertical(&self) -> bool {
        self.cfg.axis == Axis::Vertical
    }

    pub(super) fn place_of(&self, id: &str) -> Option<usize> {
        self.cfg.ids.iter().position(|i| i == id)
    }

    pub(super) fn name_of(&self, place: usize) -> String {
        self.cfg.labels.get(place).cloned().unwrap_or_default()
    }

    /// The element of the handle of an item.
    pub fn handle_of(&self, id: &str) -> String {
        format!("sort-handle-{}", self.element_of(id))
    }

    /// The element of an item on the page.
    pub fn element_of(&self, id: &str) -> String {
        format!("{}{id}", self.cfg.prefix)
    }

    pub(super) fn along(&self, e: &PointerEvent) -> f64 {
        let at = e.client_coordinates();
        if self.vertical() {
            at.y
        } else {
            at.x
        }
    }

    pub(super) fn say(&self, text: String) {
        let mut said = self.said;
        said.set(text);
    }

    /// Does the click that follows the end of a drag stop here? It does for a moment after a drop, so a row that is a link is not opened
    /// by the finger that put it down.
    pub fn swallow_click(&self) -> bool {
        *self.quiet.peek()
    }
}
