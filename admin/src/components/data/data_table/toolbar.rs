//! The bar above the rows: the page's own controls (search, filters) and the
//! Columns menu, or, while rows are selected, the bulk-actions bar.

use super::column_menu::ColumnMenu;
use super::selection::Tick;
use super::table_state::Table;
use super::types::{BulkAction, Column};
use crate::i18n::t;
use dioxus::prelude::*;

/// Is the offer "select all N" made: the whole page is selected, more rows match than the page holds, and the page can fetch them.
pub fn offers_all(
    selected: usize,
    ticked_page: bool,
    page_len: usize,
    total: usize,
    can: bool,
) -> bool {
    can && ticked_page && total > page_len && selected < total
}

#[component]
fn BulkBar(
    table: Table,
    bulk: Vec<BulkAction>,
    on_action: EventHandler<String>,
    page: Vec<String>,
    total: usize,
    on_select_all: Option<EventHandler<()>>,
) -> Element {
    let mut selection = table.selection;
    let n = table.selection.read().len();
    let ticked = table.selection.read().tick(&page) == Tick::All;
    let offer = offers_all(n, ticked, page.len(), total, on_select_all.is_some());
    rsx! {
        div { class: "dt-bulk", role: "toolbar", "aria-label": t!("components-data-table-actions-for-selected-rows"), "data-testid": "bulk-bar",
            span { class: "dt-bulk-count", "data-testid": "bulk-count", {t!("components-data-table-selected", n = n)} }
            if let (true, Some(all)) = (offer, on_select_all) {
                button { class: "btn btn-subtle btn-sm", r#type: "button", "data-testid": "bulk-select-all", onclick: move |_| all.call(()),
                    {t!("components-data-table-select-all", total = total)} }
            }
            for a in bulk {
                button {
                    key: "{a.key}",
                    class: if a.danger { "btn btn-danger btn-sm" } else { "btn btn-default btn-sm" },
                    r#type: "button",
                    "data-testid": "bulk-{a.key}",
                    onclick: {
                        let key = a.key.clone();
                        move |_| on_action.call(key.clone())
                    },
                    "{a.label}"
                }
            }
            // The actions read as one set: words only, and Clear selection right after them (issue #407).
            button { class: "btn btn-default btn-sm", r#type: "button", "data-testid": "bulk-export", onclick: move |_| on_action.call("export".into()),
                {t!("components-data-table-export-csv")} }
            button { class: "btn btn-default btn-sm", r#type: "button", "data-testid": "bulk-clear", onclick: move |_| selection.write().clear(), {t!("components-data-table-clear-selection")} }
        }
    }
}

#[component]
pub fn Toolbar(
    table: Table,
    columns: Vec<Column>,
    bulk: Vec<BulkAction>,
    on_action: EventHandler<String>,
    /// The ids of the rows of this page, how many rows match, and how to select all of them (None: the page cannot).
    page: Vec<String>,
    total: usize,
    on_select_all: Option<EventHandler<()>>,
    #[props(default)] children: Element,
) -> Element {
    let selected = !table.selection.read().is_empty();
    rsx! {
        div { class: "toolbar dt-toolbar",
            if selected {
                BulkBar { table, bulk, on_action, page, total, on_select_all }
            } else {
                {children}
                span { class: "grow" }
                ColumnMenu { table, columns }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn select_all_is_offered_when_the_page_is_selected_and_more_rows_match() {
        assert!(
            offers_all(25, true, 25, 82, true),
            "25 of 82, the whole page is selected"
        );
        assert!(
            !offers_all(3, false, 25, 82, true),
            "only some of the page is selected"
        );
        assert!(
            !offers_all(25, true, 25, 25, true),
            "the page is all there is"
        );
        assert!(
            !offers_all(82, true, 25, 82, true),
            "everything is selected already"
        );
        assert!(
            !offers_all(25, true, 25, 82, false),
            "the page cannot fetch the rest"
        );
    }
}
