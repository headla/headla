//! The header row: select-all, sortable column headers, drag handles to
//! resize, and dragging a header to reorder (the shared sortable list, `components/data/sortable`).

use super::columns::{View, ViewCol};
use super::edge::Handle;
use super::handle::HandleHead;
use super::head_buttons::{menu_id, MenuButton, SortButton};
use super::head_menu::open_at;
use super::order::column_order;
use super::resize::header_id;
use super::selection::Tick;
use super::sort;
use super::table_state::Table;
use super::types::Column;
use crate::components::icons;
use crate::components::{Sortable, Start};
use crate::i18n::t;
use dioxus::prelude::*;

/// Where a pinned cell sticks, as custom properties the style sheet reads: from the start of the row, and on a phone, where the columns that
/// are not on a phone take no room (issue #380).
pub fn pin_style(col: &ViewCol) -> String {
    let at = |name: &str, px: Option<u32>| px.map(|l| format!("{name}:{l}px"));
    [at("--pin", col.left), at("--pin-phone", col.phone_left)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(";")
}

/// How many lines a row has when it is a card on a phone, as a custom property: one per column, at least one. The card's grid has that many
/// rows, so a button spanning them all is centred on the card whatever the number of columns (issue #764).
pub fn lines_style(view: &View) -> String {
    format!("--dt-lines:{}", view.cols.len().max(1))
}

/// The classes of a header or body cell of this column.
pub fn cell_class(c: &ViewCol) -> String {
    let mut class = String::from("dt-cell");
    if c.pinned {
        class.push_str(" pinned");
    }
    if c.last_pinned {
        class.push_str(" pinned-last");
    }
    if c.phone_last_pinned {
        class.push_str(" pinned-last-phone");
    }
    if c.numeric {
        class.push_str(" numeric");
    }
    if c.hidden_on_phone {
        class.push_str(" dt-hidden-on-phone");
    }
    class
}

/// The checkbox of the selection column and of every row.
#[component]
pub fn Check(
    tick: Tick,
    label: String,
    /// Told whether Shift was held (a Shift-click on a row selects a range).
    onclick: EventHandler<bool>,
    #[props(default)] testid: String,
) -> Element {
    let state = match tick {
        Tick::None => "false",
        Tick::Some => "mixed",
        Tick::All => "true",
    };
    rsx! {
        button {
            class: "dt-check icon-tip",
            role: "checkbox",
            r#type: "button",
            "aria-checked": state,
            "aria-label": "{label}",
            "data-testid": "{testid}",
            onclick: move |e| {
                // The row around it may be a link: ticking a row must not open it.
                e.stop_propagation();
                e.prevent_default();
                onclick.call(e.modifiers().shift());
            },
            onkeydown: move |e| e.stop_propagation(),
            // A Shift-click would also select the text between the clicks.
            onmousedown: move |e| {
                if e.modifiers().shift() {
                    e.prevent_default();
                }
            },
            match tick {
                Tick::All => icons::icon("check", 12),
                Tick::Some => icons::icon("minus", 12),
                Tick::None => rsx! {},
            }
        }
    }
}

#[component]
fn HeaderCell(
    table: Table,
    col: ViewCol,
    def: Column,
    columns: Vec<Column>,
    edge: bool,
    sortable: Sortable,
) -> Element {
    let list = table.list.read().clone();
    let sorted = table.sort.read().clone();
    let handle_columns = columns.clone();
    let min = def.min;
    let id = header_id(&list, &col.key);
    let (class, style) = (
        [
            cell_class(&col).as_str(),
            "dt-th",
            sortable.item_class(&col.key),
        ]
        .join(" "),
        [Some(pin_style(&col)), sortable.item_style(&col.key)]
            .into_iter()
            .flatten()
            .collect::<Vec<_>>()
            .join(";"),
    );
    rsx! {
        div {
            class,
            id: "{id}",
            role: "columnheader",
            "aria-sort": sort::aria(&sorted, &col.key),
            "data-testid": "th-{col.key}",
            // The narrowest the column can be: the self-test reads it (issue #248).
            "data-min": min,
            style,
            // A header is dragged to a new place by a mouse, a pen or (after a rest) a finger (issue #490).
            onpointerdown: sortable.on_down(col.key.clone(), id.clone(), Start::Distance),
            onpointermove: sortable.on_move(),
            onpointerup: sortable.on_up(),
            onpointercancel: sortable.on_cancel(),
            // The column's menu (issue #513): a right-click opens it at the pointer; the buttons open it from the keyboard. A column with no
            // title has no menu, so the browser's own shows.
            oncontextmenu: {
                let (key, back, titled) = (col.key.clone(), menu_id(&id), !col.label.trim().is_empty());
                move |e| {
                    if titled {
                        e.prevent_default();
                        let at = e.client_coordinates();
                        open_at(table, &key, at.x, at.y, &back);
                    }
                }
            },
            if col.sortable {
                SortButton { table, col: col.clone(), header: id.clone() }
            } else {
                span { class: "dt-label", "{col.label}" }
            }
            if !col.label.trim().is_empty() { MenuButton { table, col: col.clone(), header: id.clone() } }
            if edge { Handle { table, col: col.clone(), def, columns: handle_columns } }
        }
    }
}

/// The place of the last column with a heading: it and the columns after it (buttons with no heading) have no divider, so no line stands
/// after the last word of the header row.
pub fn last_named(view: &View) -> usize {
    view.cols
        .iter()
        .rposition(|c| !c.label.trim().is_empty())
        .unwrap_or(0)
}

/// Does the column at `n` show an edge (a divider that resizes it)? Every column with a heading does, the last one too (issue #248:
/// it can be resized like the others), except the last one with a heading when buttons with no heading follow it: no line stands
/// between it and them (issue #342), and the buttons have none.
pub fn has_edge(view: &View, n: usize) -> bool {
    let ends = last_named(view);
    n < ends
        || (n == ends
            && n + 1 == view.cols.len()
            && view.cols.get(n).is_some_and(|c| !c.label.trim().is_empty()))
}

#[component]
pub fn HeaderRow(table: Table, columns: Vec<Column>, view: View, page_ids: Vec<String>) -> Element {
    let ticks = table.selection.read().tick(&page_ids);
    let mut selection = table.selection;
    let ids = page_ids.clone();
    let sortable = column_order(table, &columns, &view);
    rsx! {
        div { class: "dt-row dt-head-row", role: "row", style: lines_style(&view),
            if view.handle {
                HandleHead {}
            } else if view.selectable {
                div { class: "dt-cell dt-select pinned", role: "columnheader", style: "inset-inline-start:0",
                    // Nothing to select in an empty list: the cell stays (the columns keep their places) and the box is not there.
                    if !page_ids.is_empty() {
                        Check {
                            tick: ticks,
                            label: t!("components-data-table-select-all-rows-on-this"),
                            testid: "select-all",
                            onclick: move |_| selection.write().toggle_page(&ids),
                        }
                        // A phone hides the titles of the columns, so the box says in words what it does (issue #545 review); the box keeps
                        // its own name for a screen reader, and a tap on the words ticks it too.
                        span { class: "dt-select-word", "aria-hidden": "true", "data-testid": "select-all-word",
                            onclick: { let ids = page_ids.clone(); move |_| selection.write().toggle_page(&ids) },
                            {t!("components-data-table-select-all-word")} }
                    }
                }
            }
            for (n, col) in view.cols.iter().enumerate() {
                HeaderCell { key: "{col.key}", table, col: col.clone(), def: columns[col.index].clone(), columns: columns.clone(), edge: has_edge(&view, n), sortable: sortable.clone() }
            }
            if view.filler {
                div { class: "dt-cell dt-filler", "aria-hidden": "true" }
            }
            if view.preview {
                div { class: "dt-cell dt-preview-head pinned-end", role: "columnheader", "aria-label": t!("components-data-table-preview") }
            }
        }
    }
}

#[cfg(test)]
#[path = "header_tests.rs"]
mod tests;
