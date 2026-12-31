//! The right panel (the shell's `aside`): context for the current page. A page asks for its view by id (`Screen::panel`), and
//! the views are a registry of their own (`panels/`, one module per view): this file draws the chosen view, so a feature adds
//! its panel without an edit here. On a detail page the view is about that record (an item's details, history and translations;
//! a person's account; a collection's facts; a role's facts; the project settings); on a list it is the selected row; a page
//! with nothing useful has no panel. It opens and closes with the button in the page header or `]`.

pub(crate) mod panels;

use crate::app::state::AppState;
use crate::components::icons;
use crate::i18n::t;
use crate::router::Panel;
use dioxus::prelude::*;

/// The grid that holds the row with this id (and no other list that shares the number): the keyboard goes back to it, and the grid
/// points at the row with `aria-activedescendant`, which stays the active row on purpose, so the arrows go on from it.
fn grid_of_row(id: &str) -> String {
    format!("[role=grid]:has([role=row][data-id=\"{id}\"])")
}

/// Close the panel: the row it showed is let go (opening it again shows the page's own view, not a stale row) and the keyboard goes
/// back to the rows of the list it was opened from.
fn close(st: AppState) {
    let mut active = st.active;
    // A row of a list inside the panel (an item's history): the panel shows its own view again, and that list takes the focus back.
    if active.peek().as_ref().is_some_and(|row| row.inline) {
        active.set(None);
        return;
    }
    let row = active.peek().as_ref().map(|row| row.id.clone());
    active.set(None);
    st.toggle_aside();
    // The grid that holds the row the panel showed; a panel opened by anything else has no row, and the first grid takes the focus.
    let grid = row.map_or_else(|| "[role=grid]".to_string(), |id| grid_of_row(&id));
    crate::platform::focus::focus_selector(&grid);
}

#[component]
pub fn Aside() -> Element {
    let st = use_context::<AppState>();
    let panel = st.panel();
    let open = st.shell.read().aside_open && panel != Panel::NOTHING;
    if !open {
        return rsx! { aside { class: "aside", hidden: true, "aria-hidden": "true", "data-testid": "app-aside" } };
    }
    let route = st.route();
    // A selected row names the panel ("Ana created Articles #7"); without one it is "Summary".
    let (title, row_title) = match st.active.read().as_ref() {
        Some(row) => (row.title.clone(), " row-title"),
        None => (t!("shell-aside-title"), ""),
    };
    rsx! {
        aside { class: "aside", "aria-label": t!("shell-aside-title"), "data-testid": "app-aside",
            // Escape closes the panel and the keyboard goes back to the rows of the list it was opened from.
            onkeydown: move |e| {
                if e.key() == Key::Escape {
                    // Handled here: the window shortcut must not also close the whole panel (a history row only goes back to the panel's own view).
                    crate::platform::events::keep_key(&e);
                    close(st);
                }
            },
            div { class: "aside-head",
                // On a phone the panel is a sheet over the page: a grip at its top shows that the page goes on under it (issue #546 review).
                span { class: "aside-grip", "aria-hidden": "true" }
                h2 { class: "aside-title{row_title}", tabindex: "-1", "data-testid": "aside-title", "{title}" }
                button {
                    class: "btn btn-default icon-btn",
                    r#type: "button",
                    "aria-label": t!("shell-aside-close-panel"),
                    "aria-keyshortcuts": "]",
                    "data-testid": "aside-close",
                    onclick: move |_| close(st),
                    {icons::icon("x", 16)}
                }
            }
            div { class: "aside-body", {panels::render(panel, route)} }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn closing_a_row_panel_looks_for_the_grid_that_holds_that_row() {
        assert_eq!(
            grid_of_row("42"),
            "[role=grid]:has([role=row][data-id=\"42\"])"
        );
    }
}
