//! The element of a body row (issue #490): its attributes and its pointer and click handlers. The cells are its children.

use super::row::row_id;
use super::row_drag::{row_aux, row_click, RowDrag};
use super::table_state::Table;
use super::types::Row;
use crate::components::Sortable;
use dioxus::prelude::*;

/// The element of a body row: its attributes and its pointer, click and keyboard handlers; the cells are its children.
#[component]
pub fn RowFrame(
    table: Table,
    row: Row,
    index: usize,
    testid: String,
    selected: bool,
    class: String,
    style: String,
    direct: bool,
    on_open: EventHandler<String>,
    on_active: EventHandler<String>,
    live: Option<Sortable>,
    children: Element,
) -> Element {
    let list = table.list.read().clone();
    // `{id}` in the test id stands for the row id ("role-row-{id}").
    let testid = testid.replace("{id}", &row.id);
    let id = row.id.clone();
    let RowDrag {
        mut grab,
        mut slide,
        mut lift,
        mut abort,
        list: after_drag,
    } = RowDrag::of(live, &row.id, row_id(&list, &row.id));
    let page = row.open.clone().filter(|_| direct);
    let aux = row_aux(page.clone());
    let sortable_row = grab.is_some();
    let click = row_click(page.clone(), after_drag, row.id.clone(), on_open, on_active);
    rsx! {
        div {
            class,
            id: row_id(&list, &row.id),
            role: "row",
            "aria-selected": if selected { "true" } else { "false" },
            "aria-rowindex": "{index + 2}",
            // A row is named by its title (a screen reader says it as the row is reached).
            "aria-label": if row.title.is_empty() { None } else { Some(row.title.clone()) },
            "data-testid": "{testid}",
            "data-id": "{row.id}",
            style,
            // A long press picks a row up on a phone (issue #490); a click that ends a drag opens nothing.
            onpointerdown: move |e| grab.as_mut().map_or((), |f| f(e)),
            onpointermove: move |e| slide.as_mut().map_or((), |f| f(e)),
            onpointerup: move |e| lift.as_mut().map_or((), |f| f(e)),
            onpointercancel: move |e| abort.as_mut().map_or((), |f| f(e)),
            onclick: click,
            // A long press on the text of a sortable row must not open the context menu (Android), or the row is let go.
            oncontextmenu: move |e| {
                if sortable_row {
                    e.prevent_default();
                }
            },
            // A middle click opens the page in a new tab, as a link does.
            onauxclick: aux,
            ondoubleclick: move |_| {
                if page.is_none() {
                    on_open.call(id.clone());
                }
            },
            {children}
        }
    }
}
