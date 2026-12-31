//! The two buttons of a titled heading: the sort button (the words and the arrow) and the menu button (issue #513). Each also opens the
//! heading's menu from the keyboard (the context-menu key, Shift+F10) and gives the focus back to itself when the menu closes with Escape.

use super::columns::ViewCol;
use super::head_menu::{open_from, open_under, opens_menu};
use super::sort;
use super::table_state::Table;
use crate::components::icons;
use crate::i18n::{isolate, t};
use dioxus::prelude::*;

/// The id of the heading's sort button: the menu opened from it returns the focus there.
pub(super) fn sort_id(header: &str) -> String {
    format!("{header}-sort")
}

/// The id of the heading's menu button: the menu opened from it, or by a right-click on the heading, returns the focus there.
pub(super) fn menu_id(header: &str) -> String {
    format!("{header}-menu")
}

/// The keyboard handler of a button of the heading `header`: the keys that ask for the menu open it under the heading, and the focus
/// returns to the button `back` when it closes. A column with no title has no menu.
fn open_on_key(
    table: Table,
    col: &ViewCol,
    header: &str,
    back: String,
) -> impl FnMut(KeyboardEvent) {
    let (key, header, titled) = (
        col.key.clone(),
        header.to_string(),
        !col.label.trim().is_empty(),
    );
    move |e| {
        if titled && opens_menu(&e.key(), e.modifiers().shift()) {
            e.prevent_default();
            e.stop_propagation();
            open_under(table, &key, &header, &back);
        }
    }
}

#[component]
pub(super) fn SortButton(table: Table, col: ViewCol, header: String) -> Element {
    let sorted = table.sort.read().clone();
    let state = sort::aria(&sorted, &col.key);
    let arrow = match state {
        "ascending" => icons::icon("arrow-up", 12),
        "descending" => icons::icon("arrow-down", 12),
        _ => icons::icon("chevrons-up-down", 12),
    };
    let key = col.key.clone();
    let id = sort_id(&header);
    rsx! {
        button {
            id: "{id}", class: "dt-sort", r#type: "button", "data-testid": "sort-{col.key}",
            title: t!("components-data-table-sort-by", label = isolate(&col.label)),
            onclick: move |_| table.click_header(&key),
            onkeydown: open_on_key(table, &col, &header, id.clone()),
            span { class: "dt-label", "{col.label}" }
            // A faint arrow shows on hover; the sorted column keeps a solid one.
            span { class: if state == "none" { "dt-arrow" } else { "dt-arrow on" }, "data-testid": "arrow-{col.key}", {arrow} }
        }
    }
}

/// The heading's menu button, at the same place on every heading (issue #513): it opens the menu the right-click opens.
#[component]
pub(super) fn MenuButton(table: Table, col: ViewCol, header: String) -> Element {
    let (key, id) = (col.key.clone(), menu_id(&header));
    let target = id.clone();
    rsx! {
        button {
            id: "{id}", class: "dt-menu-btn icon-btn", r#type: "button", "aria-haspopup": "menu",
            "aria-label": t!("components-data-table-head-menu", label = isolate(&col.label)), "data-testid": "head-menu-btn-{col.key}",
            // A press on the button is not the start of a drag of the heading.
            onpointerdown: move |e| e.stop_propagation(),
            onclick: move |e| { e.stop_propagation(); open_from(table, &key, &target); },
            onkeydown: open_on_key(table, &col, &header, id.clone()),
            {icons::icon("ellipsis", 16)}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{menu_id, sort_id};

    /// Escape gives the focus back to a button, never to the heading's own id (a heading takes no focus).
    #[test]
    fn the_buttons_have_their_own_ids_apart_from_the_heading() {
        let h = "tbl-th-title";
        assert_ne!(sort_id(h), h);
        assert_ne!(menu_id(h), h);
        assert_ne!(sort_id(h), menu_id(h));
    }
}
