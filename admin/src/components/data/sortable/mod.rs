//! Sortable: the one way a list is put in order by hand (issue #490). A handle on each item (a button) is dragged with a mouse, a pen or
//! a finger, or used with the keyboard (Space picks the item up, the arrow keys move it, Space drops it, Escape puts it back), a long
//! press on a row picks it up on a phone, the list scrolls when the item is held near its edge, and a drop line shows where it lands.
//! Every move is told to a screen reader ("Title, moved to position 3 of 8"). The list gives its items and what a drop does; the data
//! table draws the lines and the rows, and the headers of its columns are sorted by the same code (one drag system, no other).

mod access;
mod drag;
mod keys;
mod math;
mod state;

pub use math::in_whole;
pub use state::{use_sortable, Axis, Config, Dropped, Sortable, Start};

use crate::components::icons;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;

/// The handle of an item: a button with the grip, dragged or used with the keys. `disabled` (the list is sorted by a column, so a place
/// by hand means nothing) keeps the button but says why in its tooltip.
#[component]
pub fn SortHandle(
    sortable: Sortable,
    id: String,
    #[props(default)] disabled: bool,
    #[props(default)] testid: String,
) -> Element {
    let place = sortable.cfg.ids.iter().position(|i| *i == id);
    let name = place
        .and_then(|p| sortable.cfg.labels.get(p).cloned())
        .unwrap_or_default();
    let element = sortable.handle_of(&id);
    let held = sortable.held.read().as_ref().is_some_and(|h| h.id == id);
    let hint = if disabled {
        t!("components-sortable-sorted")
    } else {
        t!("components-sortable-hint")
    };
    let blur = sortable.clone();
    rsx! {
        button {
            id: "{element}",
            class: if held { "sort-handle icon-tip held" } else { "sort-handle icon-tip" },
            r#type: "button",
            disabled,
            "aria-label": t!("components-sortable-handle", name = isolate(&name)),
            "aria-pressed": if held { "true" } else { "false" },
            "aria-description": "{hint}",
            "data-testid": "{testid}",
            onpointerdown: sortable.on_down(id.clone(), element.clone(), Start::Now),
            onpointermove: sortable.on_move(),
            onpointerup: sortable.on_up(),
            onpointercancel: sortable.on_cancel(),
            onkeydown: sortable.on_key(id),
            // A press that is not a drag must not open the row it is in, or tick it.
            onclick: move |e| e.stop_propagation(),
            oncontextmenu: move |e| e.prevent_default(),
            onblur: move |_| {
                if blur.held.peek().as_ref().is_some_and(|h| h.keyboard) {
                    blur.finish_blurred();
                }
            },
            {icons::icon("grip-vertical", 16)}
        }
    }
}

/// What a screen reader is told as an item is picked up, moved and dropped: a polite live region that is out of sight.
#[component]
pub fn SortLive(sortable: Sortable) -> Element {
    rsx! { div { class: "sr-only", role: "status", "aria-live": "polite", "data-testid": "sort-live", "{sortable.said}" } }
}
