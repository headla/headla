//! Gallery: the data table (issue #407) with 24 sample people, twice: once with its toolbar (a search box and the Columns menu),
//! sortable headings and the pages of a list longer than one page, and once with a selected row, so the bulk bar shows.

use super::{Demo, Section};
use crate::components::data_table::{
    sort_rows, use_table_with, BulkAction, Column, DataTable, Density, Paging, Row,
};
use crate::components::{words_match, ListSearch};
use dioxus::prelude::*;
use headla_core::SortKey;

/// The sample people: name, role and status, 24 different people.
const PEOPLE: [(&str, &str, &str); 24] = [
    ("Ada Lovelace", "Editor", "Active"),
    ("Grace Hopper", "Administrator", "Active"),
    ("Alan Turing", "Viewer", "Invited"),
    ("Katherine Johnson", "Editor", "Active"),
    ("Edsger Dijkstra", "Viewer", "Suspended"),
    ("Barbara Liskov", "Editor", "Active"),
    ("Donald Knuth", "Viewer", "Invited"),
    ("Margaret Hamilton", "Administrator", "Active"),
    ("Frances Allen", "Editor", "Active"),
    ("John Backus", "Viewer", "Active"),
    ("Radia Perlman", "Editor", "Invited"),
    ("Tim Berners-Lee", "Viewer", "Active"),
    ("Hedy Lamarr", "Editor", "Suspended"),
    ("Ken Thompson", "Administrator", "Active"),
    ("Annie Easley", "Viewer", "Active"),
    ("Dennis Ritchie", "Editor", "Invited"),
    ("Mary Kenneth Keller", "Viewer", "Active"),
    ("Claude Shannon", "Editor", "Active"),
    ("Evelyn Boyd Granville", "Viewer", "Invited"),
    ("Niklaus Wirth", "Editor", "Active"),
    ("Shafi Goldwasser", "Administrator", "Active"),
    ("Leslie Lamport", "Viewer", "Suspended"),
    ("Sophie Wilson", "Editor", "Active"),
    ("Vint Cerf", "Viewer", "Active"),
];

/// Rows per page in the samples.
const SIZE: usize = 10;

/// Three columns of the same kind of words: each takes a share of the width.
fn columns() -> Vec<Column> {
    vec![
        Column::new("name", "Name").sortable().min(200).grow(),
        Column::new("role", "Role").sortable().min(140).grow(),
        Column::new("status", "Status").min(120).grow(),
    ]
}

/// The badge colour of a status.
fn colour(status: &str) -> &'static str {
    match status {
        "Active" => "green",
        "Suspended" => "red",
        _ => "orange",
    }
}

fn row(i: usize, (name, role, status): (&str, &str, &str)) -> Row {
    Row {
        id: i.to_string(),
        cells: vec![
            rsx! { span { "{name}" } },
            rsx! { span { "{role}" } },
            rsx! { span { class: "badge {colour(status)}", "{status}" } },
        ],
        text: vec![name.to_string(), role.to_string(), status.to_string()],
        title: name.to_string(),
        details: vec![],
        shown: vec![],
        open: None,
        changes: vec![],
    }
}

/// One sample table: `selected` ticks the second person so the bulk bar shows; otherwise the toolbar has a search box.
#[component]
fn TableDemo(list: String, testid: String, selected: bool) -> Element {
    let cols = columns();
    // Compact until the viewer picks another density in the Columns menu; that choice is kept.
    let table = use_table_with(&list, &cols, SIZE, Density::Compact);
    let search = use_signal(String::new);
    use_hook(move || {
        let mut selection = table.selection;
        if selected {
            selection.write().toggle("1");
        }
    });
    let typed = search.read().clone();
    let mut all: Vec<Row> = PEOPLE
        .iter()
        .enumerate()
        .filter(|(_, p)| words_match(&typed, &[p.0, p.1, p.2]))
        .map(|(i, p)| row(i, *p))
        .collect();
    sort_rows(
        &mut all,
        table.sort_param(),
        &["name", "role"],
        |r, column| {
            SortKey::text(
                r.text
                    .get(usize::from(column == "role"))
                    .map_or("", String::as_str),
            )
        },
    );
    let total = all.len();
    let (page, size) = (*table.page.read(), *table.size.read());
    let shown: Vec<Row> = all
        .into_iter()
        .skip((page.max(1) - 1) * size)
        .take(size)
        .collect();
    let (mut page_sig, mut size_sig) = (table.page, table.size);
    rsx! {
        DataTable {
            table,
            columns: cols,
            rows: shown,
            fill: false,
            selectable: true,
            open_panel: false,
            bulk: vec![BulkAction::new("archive", "Archive")],
            paging: Paging {
                page,
                size,
                total,
                on_page: EventHandler::new(move |p| page_sig.set(p)),
                on_size: EventHandler::new(move |s| { size_sig.set(s); page_sig.set(1); }),
            },
            // What is typed may match only a few rows: show them from the first page.
            toolbar: rsx! { ListSearch { value: search, label: "Search", testid: "{testid}-search", on_input: move |_| page_sig.set(1) } },
            noun: "person",
            nouns: "people",
            testid,
        }
    }
}

#[component]
pub fn TableSections() -> Element {
    rsx! {
        Section { id: "table", title: "Data table", note: "A list with a toolbar, sortable headings and pages. Selecting a row shows the bulk actions.",
            Demo { title: "24 people", TableDemo { list: "gallery-people", testid: "g-table", selected: false } }
            Demo { title: "24 people, 1 selected", TableDemo { list: "gallery-people-selected", testid: "g-table-selected", selected: true } }
        }
    }
}
