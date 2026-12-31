//! The grid itself: the header row, the body rows and the keyboard moves
//! (arrows, Enter opens the item, Space the quick look, Escape clears the selection).

use super::columns::View;
use super::header::HeaderRow;
use super::host::{use_table_host, ActiveRow, TableHost};
use super::keys::{self, RowKey};
use super::row::{row_id, BodyRow};
use super::skeleton::Skeleton;
use super::table_state::Table;
use super::types::{Column, Row};
use crate::components::{use_shell, Shell, Sortable};
use dioxus::prelude::*;

/// The columns of the whole table, as custom properties written once, on the grid: the header and every row take them from there, so a row
/// cannot differ from the header (issue #1212). The style sheet takes the phone's below 600 px (issue #380).
pub fn grid_style(view: &View) -> String {
    format!(
        "--dt-cols:{};--dt-min:{}px;--dt-cols-phone:{};--dt-min-phone:{}px",
        view.template, view.min_width, view.phone_template, view.phone_min_width
    )
}

/// Make a row the active one: the keyboard is on it and the right panel shows it.
fn activate(table: Table, host: Option<TableHost>, row: &Row) {
    let mut active = table.active;
    active.set(Some(row.id.clone()));
    let Some(mut panel) = host.map(|h| h.active) else {
        return;
    };
    panel.set(Some(ActiveRow::from(row)));
}

/// Scroll a row into view (after the keyboard moved to it).
fn scroll_to(id: &str) {
    crate::platform::dom::scroll_to(id);
}

/// Keep the active row in view when the keyboard moves it.
fn use_scroll_to_active(table: Table) {
    use_effect(move || {
        if let Some(id) = table.active.read().as_ref() {
            scroll_to(&row_id(&table.list.peek(), id));
        }
    });
}

/// Arrow keys move the active row, Enter opens it, Space shows it in the right panel, Escape clears the selection.
fn on_key(
    e: KeyboardEvent,
    table: Table,
    host: Option<TableHost>,
    rows: &[Row],
    (open, preview): (EventHandler<String>, EventHandler<String>),
) {
    let key = e.key().to_string();
    let current = table
        .active
        .peek()
        .as_ref()
        .and_then(|id| rows.iter().position(|r| &r.id == id));
    if let Some(nav) = keys::nav_of(&key) {
        e.prevent_default();
        if let Some(row) = keys::move_active(current, rows.len(), nav).and_then(|i| rows.get(i)) {
            activate(table, host, row);
        }
        return;
    }
    let mut selection = table.selection;
    let row = current.and_then(|i| rows.get(i));
    match (keys::row_key_of(&key), row) {
        (Some(RowKey::Open), Some(row)) => open.call(row.id.clone()),
        (Some(RowKey::Preview), Some(row)) => {
            e.prevent_default();
            preview.call(row.id.clone());
        }
        (Some(RowKey::Clear), _) => selection.write().clear(),
        _ => {}
    }
}

/// What opening a row does: a row that has a page (and a table that opens it with a click) closes the right panel, so that the page is not
/// narrowed by it, and goes to the page; any other row is the page's to open.
fn opener(
    rows: Vec<Row>,
    shell: Option<Shell>,
    direct: bool,
    on_open: EventHandler<String>,
) -> EventHandler<String> {
    EventHandler::new(move |id: String| {
        match rows
            .iter()
            .find(|r| r.id == id)
            .and_then(|r| r.open.clone())
        {
            Some(route) if direct => {
                if let Some(shell) = shell {
                    shell.close_aside.call(());
                    shell.navigate.call(route);
                }
            }
            _ => on_open.call(id),
        }
    })
}

/// What the quick look of a row does: the row becomes the active one and the right panel opens on it.
fn previewer(
    rows: Vec<Row>,
    table: Table,
    (host, shell): (Option<TableHost>, Option<Shell>),
    open_panel: bool,
    on_active: EventHandler<String>,
) -> EventHandler<String> {
    EventHandler::new(move |id: String| {
        if let Some(r) = rows.iter().find(|r| r.id == id) {
            activate(table, host, r);
        }
        if let (true, Some(shell)) = (open_panel, shell) {
            shell.open_aside.call(());
            // The quick look is read next: the keyboard goes into it, and Escape brings it back to the rows.
            crate::app::arrival::arrive_in_aside();
        }
        on_active.call(id);
    })
}

#[component]
fn Body(
    table: Table,
    rows: Vec<Row>,
    view: View,
    loading: bool,
    testid: String,
    direct: bool,
    on_open: EventHandler<String>,
    on_active: EventHandler<String>,
    sortable: Option<Sortable>,
) -> Element {
    if loading && rows.is_empty() {
        return rsx! { Skeleton { view } };
    }
    let active = table.active.read().clone();
    let selection = table.selection.read().clone();
    let ids: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();
    rsx! {
        div { class: "dt-body", role: "rowgroup",
            for (i, row) in rows.iter().enumerate() {
                BodyRow {
                    key: "{row.id}",
                    table,
                    row: row.clone(),
                    view: view.clone(),
                    index: i,
                    testid: testid.clone(),
                    selected: selection.contains(&row.id),
                    active: active.as_deref() == Some(row.id.as_str()),
                    ids: ids.clone(),
                    direct,
                    on_open,
                    on_active,
                    sortable: sortable.clone(),
                }
            }
        }
    }
}

/// What an empty table that is not loading shows.
#[component]
fn Placeholder(empty: String, action: Element) -> Element {
    rsx! { div { class: "empty", "data-testid": "empty-state", "{empty}" {action} } }
}

#[component]
pub fn Grid(
    table: Table,
    columns: Vec<Column>,
    rows: Vec<Row>,
    view: View,
    selectable: bool,
    loading: bool,
    /// What to say when there are no rows.
    empty: String,
    /// What is offered under it.
    empty_action: Element,
    /// Nothing narrows the list: an empty one then has no header (a list narrowed to nothing keeps its columns where they stood).
    blank: bool,
    /// The grid's accessible name ("articles").
    label: String,
    /// How many rows exist, for screen readers.
    count: usize,
    testid: String,
    row_testid: String,
    open_panel: bool,
    /// A row that has a page opens it with a click.
    direct: bool,
    on_open: EventHandler<String>,
    on_active: EventHandler<String>,
    sortable: Option<Sortable>,
) -> Element {
    let (host, shell) = (use_table_host(), use_shell());
    let list = table.list.read().clone();
    let active = table.active.read().clone();
    let page_ids: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();
    use_scroll_to_active(table);
    let key_rows = rows.clone();
    let col_count = view.cols.len();
    let (none, style) = (rows.is_empty(), grid_style(&view));
    let (go, pick) = (
        opener(rows.clone(), shell, direct, on_open),
        previewer(rows.clone(), table, (host, shell), open_panel, on_active),
    );
    rsx! {
        div { class: if loading && !none { "dt-scroll dt-loading" } else { "dt-scroll" },
            div {
                class: "dt-grid",
                style,
                role: "grid",
                tabindex: "0",
                "aria-label": "{label}",
                "aria-rowcount": "{count + 1}",
                "aria-colcount": "{col_count}",
                "aria-multiselectable": if selectable { "true" } else { "false" },
                "aria-activedescendant": active.as_ref().map(|id| row_id(&list, id)),
                "data-testid": "{testid}",
                onkeydown: move |e| on_key(e, table, host, &key_rows, (go, pick)),
                // An empty list that nothing narrows has no header: its message says it all (issue #341).
                if !(none && !loading && blank) {
                    div { class: "dt-head", role: "rowgroup",
                        HeaderRow { table, columns, view: view.clone(), page_ids }
                    }
                }
                Body { table, rows, view, loading, testid: row_testid, direct, on_open: go, on_active: pick, sortable }
            }
            if none && !loading { Placeholder { empty, action: empty_action } }
        }
    }
}

#[cfg(test)]
#[path = "grid_tests.rs"]
mod tests;
