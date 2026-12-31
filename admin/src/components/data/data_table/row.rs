//! One body row: a selection checkbox, one cell per visible column and, at the end, the preview button. A row that has a page opens it with
//! a click (and Enter); its first cell holds a real link (`<a href>`) laid over the cell, so the browser's own Ctrl/Cmd-click, middle click
//! and "open in a new tab" work; a click elsewhere in the row with a modifier key, or a middle click, opens the page in a new tab too.
//! Space or the preview button opens the quick look in the right panel. A row without a page: a click makes it active and opens the
//! panel, a double click (or Enter) opens it.

use super::columns::{View, ViewCol};
use super::handle::HandleCell;
use super::header::{cell_class, lines_style, pin_style, Check};
use super::keys::opens_here;
use super::row_frame::RowFrame;
use super::selection::Tick;
use super::table_state::Table;
use super::tip;
use super::types::Row;
use crate::components::{icons, Sortable};
use crate::i18n::{isolate, t};
use crate::router::Route;
use dioxus::prelude::*;

/// The id of a body row element (the grid points at it with `aria-activedescendant`).
pub fn row_id(list: &str, id: &str) -> String {
    format!("dt-{list}-row-{id}")
}

/// The classes of a body row.
fn row_class(selected: bool, active: bool) -> &'static str {
    match (selected, active) {
        (true, true) => "dt-row dt-body-row selected active",
        (true, false) => "dt-row dt-body-row selected",
        (false, true) => "dt-row dt-body-row active",
        (false, false) => "dt-row dt-body-row",
    }
}

/// The class and the style of a body row: its state, the lines of its card, and what the sortable list says of it (the row held, the
/// row the drop line is beside).
fn row_look(
    view: &View,
    id: &str,
    selected: bool,
    active: bool,
    sortable: Option<&Sortable>,
) -> (String, String) {
    let class = row_class(selected, active);
    let Some(s) = sortable else {
        return (class.into(), lines_style(view));
    };
    let style = [Some(lines_style(view)), s.item_style(id)]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(";");
    ([class, "sortable", s.item_class(id)].join(" "), style)
}

/// The checkbox cell at the start of a row.
#[component]
fn SelectCell(table: Table, id: String, selected: bool, page: Vec<String>) -> Element {
    let mut selection = table.selection;
    // A closed row keeps its cell (the columns keep their places) and has no box.
    let closed = selection.read().is_closed(&id);
    rsx! {
        div { class: "dt-cell dt-select pinned", role: "gridcell", style: "inset-inline-start:0",
            if closed { span { class: "dt-select-gap", "aria-hidden": "true" } } else { Check {
                tick: if selected { Tick::All } else { Tick::None },
                label: t!("components-data-table-select-row"),
                testid: "select-row",
                // A Shift-click selects every row from the one ticked last to this one.
                onclick: move |shift: bool| {
                    if shift {
                        selection.write().toggle_range(&page, &id);
                    } else {
                        selection.write().toggle(&id);
                    }
                },
            } }
        }
    }
}

/// The class of the cell that holds the link of its row.
const LINK_CELL: &str = "dt-link-cell";

/// The link of a row: laid over its first cell, empty and out of the order of Tab and of the screen readers (the grid has the keyboard: arrows,
/// Enter and Space), so that the browser treats the row as a link: Ctrl/Cmd-click, a middle click, the context menu.
#[component]
fn RowLink(route: Route, id: String, on_open: EventHandler<String>) -> Element {
    rsx! {
        a {
            class: "dt-row-link",
            href: "{route.path()}",
            tabindex: "-1",
            "aria-hidden": "true",
            "data-testid": "row-link",
            onclick: move |e: MouseEvent| {
                let m = e.modifiers();
                // With a modifier key the click is the browser's: a new tab or window.
                if opens_here(m.ctrl(), m.meta(), m.shift(), m.alt()) {
                    e.prevent_default();
                    on_open.call(id.clone());
                }
            },
        }
    }
}

/// One cell of a body row. It shows a tooltip when its text is cut off or says more than it shows. The first cell of a row that has a page
/// holds the link of the row.
#[component]
fn BodyCell(
    table: Table,
    row: Row,
    col: ViewCol,
    link: Option<Route>,
    on_open: EventHandler<String>,
) -> Element {
    let list = table.list.read().clone();
    let id = tip::cell_id(&row_id(&list, &row.id), &col.key);
    let said = row.text.get(col.index).cloned().unwrap_or_default();
    let (on_id, shown) = (id.clone(), row.cells.get(col.index).cloned());
    let linked = link.is_some();
    let class = if link.is_some() {
        format!("{} {}", cell_class(&col), LINK_CELL)
    } else {
        cell_class(&col)
    };
    rsx! {
        div {
            id: "{id}",
            class,
            role: "gridcell",
            style: pin_style(&col),
            // A phone shows the column's name before the value: its rows are stacked, so no header stands over them (issue #248 review).
            "data-label": "{col.label}",
            // The name of a row that has a page may take two lines on a phone, instead of being cut after a few letters (issue #341).
            "data-layout-ok": if linked { Some("wrap: the name of a row takes two lines on a phone") } else { None },
            onmouseenter: move |_| tip::show(table, &on_id, &said),
            onmouseleave: move |_| tip::hide_soon(table),
            {shown.unwrap_or(rsx! {})}
            if let Some(route) = link {
                RowLink { route, id: row.id.clone(), on_open }
            }
        }
    }
}

/// The last cell of a row: the button that opens the quick look (the right panel) of the row.
#[component]
fn PreviewCell(title: String, on_preview: EventHandler<()>) -> Element {
    let label = t!("components-data-table-preview-row", title = isolate(&title));
    rsx! {
        div { class: "dt-cell dt-preview pinned-end", role: "gridcell",
            button {
                // A bordered icon button, as the row buttons of the data model are (issue #262).
                class: "btn btn-default icon-btn",
                r#type: "button",
                "aria-label": "{label}",
                "data-testid": "row-preview",
                // The row is a link: the button must not follow it.
                onclick: move |e| {
                    e.stop_propagation();
                    e.prevent_default();
                    on_preview.call(());
                },
                onkeydown: move |e| e.stop_propagation(),
                {icons::icon("eye", 16)}
            }
        }
    }
}

#[component]
pub fn BodyRow(
    table: Table,
    row: Row,
    view: View,
    index: usize,
    testid: String,
    selected: bool,
    active: bool,
    /// The ids of the rows of this page, in order (a Shift-click selects a range of them).
    ids: Vec<String>,
    /// The row has a page and opens it with a click.
    direct: bool,
    on_open: EventHandler<String>,
    on_active: EventHandler<String>,
    sortable: Option<Sortable>,
) -> Element {
    // A list sorted by a column has no place by hand: its handles are off and no long press picks a row up.
    let live = sortable.clone().filter(|_| table.sort_param().is_none());
    let (class, style) = row_look(&view, &row.id, selected, active, live.as_ref());
    let id_preview = row.id.clone();
    rsx! {
        RowFrame { table, row: row.clone(), index, testid, selected, class, style, direct, on_open, on_active, live,
            RowCells {
                table,
                row,
                view,
                selected,
                ids,
                direct,
                on_open,
                on_preview: move |()| on_active.call(id_preview.clone()),
                sortable,
            }
        }
    }
}

/// The cells of a body row: the handle or the checkbox, one cell per visible column, the filler and the preview button.
#[component]
fn RowCells(
    table: Table,
    row: Row,
    view: View,
    selected: bool,
    ids: Vec<String>,
    direct: bool,
    on_open: EventHandler<String>,
    on_preview: EventHandler<()>,
    sortable: Option<Sortable>,
) -> Element {
    let first = view.cols.first().map(|c| c.key.clone());
    rsx! {
            if let (true, Some(s)) = (view.handle, sortable.clone()) {
                HandleCell { table, sortable: s, id: row.id.clone() }
            } else if view.selectable {
                SelectCell { table, id: row.id.clone(), selected, page: ids }
            }
            for col in view.cols.iter() {
                BodyCell {
                    key: "{col.key}",
                    table,
                    row: row.clone(),
                    col: col.clone(),
                    link: page_of(&row, direct).filter(|_| first.as_deref() == Some(col.key.as_str())),
                    on_open,
                }
            }
            if view.filler {
                div { class: "dt-cell dt-filler", "aria-hidden": "true" }
            }
            if view.preview {
                PreviewCell { title: row.title.clone(), on_preview }
            }
    }
}

/// The page a row opens, when a click opens it.
fn page_of(row: &Row, direct: bool) -> Option<Route> {
    row.open.clone().filter(|_| direct)
}
