//! The list of collections with their field count and kind.

use super::collection_order::{arranged, use_collection_sortable, Places};
use crate::app::state::{AppState, CollectionInfo, Schema};
use crate::components::data_table::{sort_rows, use_table, Column, DataTable, Row};
use crate::components::{words_match, ListSearch};
use crate::features::model;
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;
use headla_core::SortKey;

/// The columns. On a phone each collection is a card with every value on a line of its own under its column's name, so the kind and
/// the note are there too (issue #546 review) and no badge is cut.
fn columns(folders: bool) -> Vec<Column> {
    let folder = Column::new("folder", &t!("model-collection-list-folder"))
        .sortable()
        .min(120);
    vec![
        // The name is short; the note takes the free room, so it is not cut (issue #341). The folder is there when a collection is in one.
        Column::new("title", &t!("common-collection"))
            .sortable()
            .min(140),
    ]
    .into_iter()
    .chain(folders.then_some(folder))
    .chain([
        Column::new("fields", &t!("common-fields"))
            .sortable()
            .numeric()
            // Room for the word, its arrow and the menu button after the end padding of the numbers (issue #513): 90 cut it to "Fi...".
            .min(112),
        Column::new("kind", &t!("common-kind")).sortable().min(112),
        Column::new("description", &t!("common-note"))
            .sortable()
            // The note takes all the free room (it is on one line wherever the card is wide). Beside the open panel the card is 516 px and
            // the other columns leave 108 px for it: more would scroll the table sideways (rule `fit`, issue #1061).
            .min(108)
            .grow(),
    ])
    .collect()
}

fn kind_of(c: &CollectionInfo) -> String {
    if c.is_single {
        t!("common-single-item")
    } else {
        t!("model-collection-list-collection")
    }
}

/// What the table sorts a collection by, for a column.
fn sort_key(c: &CollectionInfo, column: &str) -> SortKey {
    match column {
        "title" => SortKey::text(&c.title()),
        "folder" => SortKey::text(&c.group),
        "fields" => SortKey::Num(c.fields.len() as f64),
        "kind" => SortKey::text(&kind_of(c)),
        _ => SortKey::text(&c.description),
    }
}

fn row(c: &CollectionInfo, folders: bool) -> Row {
    let (title, name, kind) = (c.title(), c.name.clone(), kind_of(c));
    let (fields, note) = (c.fields.len().to_string(), c.description.clone());
    let (single, folder) = (c.is_single, c.group.trim().to_string());
    let (cell_title, cell_fields, cell_note) = (title.clone(), fields.clone(), note.clone());
    let cell_folder = folder.clone();
    let first = rsx! { span { "{cell_title}" } };
    let (mut cells, mut text) = (vec![first], vec![title.clone()]);
    if folders {
        cells.push(rsx! { span { class: "dimmed", "{cell_folder}" } });
        text.push(folder.clone());
    }
    cells.extend([
        rsx! { span { class: "num", "{cell_fields}" } },
        // A chip's word starts with a capital, as every chip does (issue #341).
        rsx! { span { class: if single { "badge violet" } else { "badge accent" }, "data-code": if single { "single" } else { "collection" }, {headla_core::title_case(&kind)} } },
        // An empty note shows a dash, so the card of a phone never has a label with nothing beside it.
        rsx! { span { class: "dimmed note-wrap", if cell_note.is_empty() { "—" } else { "{cell_note}" } } },
    ]);
    text.extend([fields.clone(), kind.clone(), note.clone()]);
    Row {
        id: name.clone(),
        cells,
        text,
        title,
        shown: vec![],
        details: vec![
            (t!("common-table"), name.clone()),
            (t!("common-fields"), fields),
            (t!("common-kind"), kind),
            (t!("common-note"), note),
        ],
        open: Some(Route::Model(model::Route::Collection(name))),
        changes: vec![],
    }
}

/// The list of the collections. A person who may change the data model (`reorder`) puts them in order by dragging a handle, and into or
/// out of a folder by dropping one beside the others of it (issue #490).
#[component]
pub fn CollectionsTable(schema: Schema, reorder: bool) -> Element {
    let st = use_context::<AppState>();
    let phone = crate::app::state::prefs::window_width() <= 600;
    let pending = use_signal(|| None::<Places>);
    let all = arranged(&schema.collections, pending.read().as_ref());
    let folders = all.iter().any(|c| !c.group.trim().is_empty());
    let columns = columns(folders);
    let table = use_table(
        if phone {
            "model.collections.phone"
        } else {
            "model.collections"
        },
        &columns,
        25,
    );
    let search = use_signal(String::new);
    let mut sorted: Vec<&CollectionInfo> = all
        .iter()
        .filter(|c| words_match(&search.read(), &[&c.title(), &c.name, &c.description]))
        .collect();
    sort_rows(
        &mut sorted,
        table.sort_param(),
        &["title", "folder", "fields", "kind", "description"],
        |c, column| sort_key(c, column),
    );
    let shown: Vec<CollectionInfo> = sorted.into_iter().cloned().collect();
    let sortable = use_collection_sortable(&all, &shown, table, pending);
    let rows: Vec<Row> = shown.iter().map(|c| row(c, folders)).collect();
    let go = move |name: String| st.navigate(Route::Model(model::Route::Collection(name)));
    rsx! {
        DataTable {
            table,
            columns,
            rows,
            sortable: reorder.then_some(sortable.clone()),
            open_panel: false,
            toolbar: rsx! { ListSearch { value: search, label: t!("model-model-search"), testid: "collection-search" } },
            on_active: go,
            on_open: go,
            noun: t!("model-model-noun-collection"),
            nouns: t!("model-model-nouns-collections"),
            empty: t!("common-no-collections-yet"),
            testid: "collections-table",
            row_testid: "collection-row",
        }
    }
}
