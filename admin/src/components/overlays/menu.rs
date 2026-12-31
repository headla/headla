//! The parts of a menu besides its items (issue #406): a heading over a group of items and a line between groups. The
//! items themselves are `button.menu-item` with `role="menuitem"` inside a [`super::Popover`] with `menu` set, so the
//! arrow keys of the popover move between them; a heading and a line are skipped by those keys (they are not items).

use dioxus::prelude::*;

/// A small dimmed heading over a group of items of a menu.
#[component]
pub fn MenuLabel(text: String, #[props(default)] testid: String) -> Element {
    rsx! {
        div { class: "menu-label", role: "presentation", "data-testid": "{testid}", "{text}" }
    }
}

/// A line between two groups of items of a menu.
#[component]
pub fn MenuDivider() -> Element {
    rsx! {
        div { class: "menu-sep", role: "separator" }
    }
}
