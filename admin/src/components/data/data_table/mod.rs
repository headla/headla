//! DataTable: the one list component of the admin. It fills its area, keeps its
//! header in view, sorts by clicking a header (the page sends `sort` to the
//! API), and lets the user resize, reorder, hide and pin columns, choose a row
//! height, select rows for bulk actions, and move with the keyboard. Column
//! settings are remembered per user and per list.
//!
//! A page calls [`use_table`] for the state, builds [`Column`]s and [`Row`]s
//! from its data, and renders [`DataTable`].

mod column_menu;
mod columns;
mod edge;
mod export;
mod fit;
mod footer;
mod grid;
mod handle;
mod head_buttons;
mod head_menu;
mod header;
mod host;
mod keys;
mod local_sort;
mod menu_entries;
mod narrow;
mod order;
mod pins;
mod props;
mod resize;
mod row;
mod row_drag;
mod row_frame;
mod rows_fit;
mod selection;
mod skeleton;
mod sort;
mod table_state;
mod text_size;
mod tip;
mod toolbar;
mod tracks;
mod types;

pub use host::{ActiveRow, TableHost};
pub use local_sort::sort_rows;
pub use row::row_id;
pub use table_state::{use_table, use_table_with, Table, PAGE_SIZES};
pub use types::{BulkAction, Change, Column, Density, Paging, Row};

use crate::components::{card_label_width, SortLive};
use dioxus::prelude::*;
use fit::use_content_widths;
use footer::Footer;
use grid::Grid;
use head_menu::HeadMenu;
use host::use_columns;
use narrow::use_narrow;
use props::DataTableProps;
use resize::ResizeOverlay;
use rows_fit::use_rows_fit;
use toolbar::Toolbar;

/// Download the selected rows of this page as CSV.
fn export_selected(rows: &[Row], view: &columns::View, ids: &[String], list: &str) {
    let headers: Vec<String> = view.cols.iter().map(|c| c.label.clone()).collect();
    let body: Vec<Vec<String>> = rows
        .iter()
        .filter(|r| ids.contains(&r.id))
        .map(|r| {
            view.cols
                .iter()
                .map(|c| r.text.get(c.index).cloned().unwrap_or_default())
                .collect()
        })
        .collect();
    let numeric: Vec<bool> = view.cols.iter().map(|c| c.numeric).collect();
    export::download(
        &format!("{list}.csv"),
        &export::csv(&headers, &body, &numeric),
    );
}

/// What a bulk-bar button does: export is built in, the rest goes to the page.
fn bulk_runner(
    table: Table,
    rows: Vec<Row>,
    view: columns::View,
    on_bulk: EventHandler<(String, Vec<String>)>,
) -> impl FnMut(String) + 'static {
    move |action: String| {
        let ids = table.selection.peek().ids();
        if action == "export" {
            export_selected(&rows, &view, &ids, &table.list.peek());
        } else {
            on_bulk.call((action, ids));
        }
    }
}

#[component]
pub fn DataTable(props: DataTableProps) -> Element {
    let (table, rows) = (props.table, props.rows.clone());
    let closed = props.closed.clone();
    use_effect(use_reactive!(|(closed,)| {
        let mut selection = table.selection;
        selection.write().close(&closed);
    }));
    let (columns, percent) = use_columns(&props.columns);
    // Rows put in order by hand have a column of handles where a table of selectable rows has its checkboxes (issue #490).
    let by_hand = props.sortable.is_some() && !props.selectable;
    let mut view = table
        .layout
        .read()
        .clone()
        .reconcile(&columns)
        .view_fitting(&columns, props.selectable || by_hand, &table.needs.read());
    view.handle = by_hand;
    let ready = !rows.is_empty() && !props.loading;
    use_content_widths(table, (&columns, &view), &rows, (ready, percent));
    use_narrow(
        table,
        view.cols.first().map(|c| c.key.clone()),
        props.fold,
        ready,
    );
    use_rows_fit(table, ready);
    // A quick look button at the end of each row of a table that has a panel to look in: the rows open a page, or (a log) the panel is what
    // a row opens, and the button shows that it opens (issue #342).
    let direct = props.direct;
    let preview =
        props.open_panel && (!direct || rows.is_empty() || rows.iter().any(|r| r.open.is_some()));
    let view = if preview { view.with_preview() } else { view };
    let run = bulk_runner(table, rows.clone(), view.clone(), props.on_bulk);
    let count = props
        .total
        .or(props.paging.as_ref().map(|p| p.total))
        .unwrap_or(rows.len());
    // An empty list shows its message without "0 items" under it; when nothing narrows it, without its toolbar and header too (issue #341).
    let empty = count == 0 && rows.is_empty() && !props.loading;
    let density = table.density.read().name();
    // The labels of a phone's card share one width, from their words (issue #1033): pixels at the default text size, which the style sheet scales. A wide window does not read it.
    let labels: Vec<String> = view.cols.iter().map(|c| c.label.clone()).collect();
    let label_width = card_label_width(&labels);
    let mut class = format!(
        "card flush dt density-{density}{}",
        if props.fill { " dt-fill" } else { "" }
    );
    if props.stack {
        class.push_str(" dt-stack");
    }
    let card_id = resize::card_id(&table.list.read());
    rsx! {
        div { class, id: "{card_id}", style: "--dt-label:{label_width}", "data-testid": "table-card", "aria-busy": if props.loading { "true" } else { "false" },
            if !(empty && props.blank) {
            Toolbar {
                table,
                columns: columns.clone(),
                bulk: props.bulk,
                on_action: run,
                page: rows.iter().map(|r| r.id.clone()).collect::<Vec<_>>(),
                total: count,
                on_select_all: props.on_select_all,
                {props.toolbar}
            }
            }
            Grid {
                table,
                columns: columns.clone(),
                rows,
                view,
                selectable: props.selectable,
                open_panel: props.open_panel,
                direct,
                loading: props.loading,
                empty: props.empty,
                empty_action: props.empty_action,
                blank: props.blank,
                label: props.nouns.clone(),
                count,
                testid: props.testid,
                row_testid: props.row_testid,
                on_open: props.on_open,
                on_active: props.on_active,
                sortable: props.sortable.clone(),
            }
            if let Some(sortable) = props.sortable.clone() {
                SortLive { sortable }
            }
            if !empty {
                Footer { total: count, noun: props.noun, nouns: props.nouns, paging: props.paging }
            }
            HeadMenu { table, columns: columns.clone(), on_filter: props.on_filter }
            ResizeOverlay { table, columns }
            tip::CellTip { table }
        }
    }
}

/// The narrowest the rows of a table with these columns and checkboxes get before it scrolls sideways, for the tests of the pages.
#[cfg(test)]
pub fn narrowest(columns: &[Column]) -> u32 {
    let layout = columns::ColumnLayout::from_defaults(columns);
    layout.view(columns, true).min_width
}
