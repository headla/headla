//! A collection's items: search, filters, sorting and pagination run on the
//! server; the list is the shared [`DataTable`]. "New" needs the right to add, the bulk delete the right to delete, and a person who
//! may only read the items gets a short notice (issue #545).

mod cells;
mod chips;
mod conditions;
mod delete;
mod everything;
mod filters;
mod linked;
mod panel;
mod place;
mod rows;
mod sorting;
mod sync;
mod toolbar;
mod value;

use super::collection_head::CollectionHead;
use crate::app::state::Rights;
use crate::app::state::{AppState, CollectionInfo, Schema};
use crate::components::data_table::{use_table, BulkAction, Column, DataTable, Table};
use crate::components::{Action, Alert, Confirm, ErrorAlert, NotFound};
use crate::features::items;
use crate::features::items::api as items_api;
use crate::i18n::{isolate, t};
use crate::router::Route;
use delete::{delete_selected, delete_title};
use dioxus::prelude::*;
use filters::{filter_json, Filter};
use headla_wire::answer::Count;
use headla_wire::items::Item;
use sorting::sort_for_api;
use toolbar::Toolbar;

#[component]
pub fn CollectionPage(collection: String) -> Element {
    let st = use_context::<AppState>();
    let schema = st.schema.read().clone().unwrap_or_default();
    let Some(info) = schema.collection(&collection).cloned() else {
        return rsx! { NotFound { title: t!("not-found-collection-title"), text: t!("items-content-there-is-no-collection-called", collection = isolate(&collection)) } };
    };
    if info.is_single {
        return rsx! { crate::features::items::pages::item::ItemPage { collection: collection.clone(), id: None } };
    }
    rsx! { ItemTable { info, schema } }
}

/// What the toolbar controls: search text, filters and the page.
#[derive(Clone, Copy, PartialEq)]
pub struct View {
    pub search: Signal<String>,
    pub page: Signal<usize>,
    pub filters: Signal<Vec<Filter>>,
    /// A field a column heading asked to filter by (issue #513): the filter panel opens on it, then clears this.
    pub pick: Signal<Option<String>>,
}

/// The query string for one page of the table.
fn query(info: &CollectionInfo, v: View, size: usize, sort: Option<String>) -> String {
    let fields = rows::fields(info);
    let fl = (v.filters)();
    let filter = (!fl.is_empty()).then(|| filter_json(&fl));
    items_api::query(&fields, size, (v.page)(), &(v.search)(), sort, filter)
}

/// What an empty list says; it invites the first item only a person who may add one (`create`).
fn empty_text(info: &CollectionInfo, all: u64, create: bool) -> String {
    if all == 0 && !create {
        t!("items-content-no-items-yet", nouns = info.many())
    } else if all == 0 {
        t!(
            "items-content-no-items-yet-create-first",
            nouns = info.many()
        )
    } else {
        t!(
            "items-content-no-items-match-search-or",
            nouns = info.many()
        )
    }
}

/// What a page of items holds, with the counts the answer carried.
type Loaded = (Vec<Item>, Count);

/// (items on the page, items that match, items in the collection).
fn counts(body: &Option<Loaded>) -> (Vec<Item>, usize, u64) {
    let Some((items, count)) = body else {
        return (vec![], 0, 0);
    };
    let matching = count.matching.unwrap_or(items.len() as u64);
    (
        items.clone(),
        matching as usize,
        count.all.unwrap_or(matching),
    )
}

/// The columns of the table and the name its settings are kept under. A phone (600 px and below) has columns and settings of its own:
/// the title and the status first, the rest in the column menu. A window up to 900 px (a tablet) has room for two more, the ones that are
/// narrow (a person, a number).
fn layout(info: &CollectionInfo) -> (Vec<Column>, String) {
    let width = crate::app::state::prefs::window_width();
    if width <= 600 {
        (
            rows::for_phone(info, rows::columns(info), 0),
            format!("items.{}.phone", info.name),
        )
    } else if crate::app::state::layout::is_phone(width) {
        (
            rows::for_phone(info, rows::columns(info), 2),
            format!("items.{}.tablet", info.name),
        )
    } else {
        (rows::columns(info), format!("items.{}", info.name))
    }
}

#[component]
fn ItemTable(info: CollectionInfo, schema: Schema) -> Element {
    let st = use_context::<AppState>();
    let (columns, list) = layout(&info);
    let table = use_table(&list, &columns, sync::DEFAULT_SIZE);
    // Where the address says the person was (a reload, Back from an item): the page, search, sort and filters.
    let asked = use_hook(sync::from_address);
    let (for_restore, searched, filtered) =
        (asked.clone(), asked.search.clone(), asked.filters.clone());
    use_hook(move || sync::restore(table, &for_restore));
    let view = View {
        search: use_signal(move || searched),
        page: table.page,
        filters: use_signal(move || filtered),
        pick: use_signal(|| None),
    };
    sync::use_place_in_address(table, view);
    let (name, for_query, schema_for_query) = (info.name.clone(), info.clone(), schema.clone());
    let data = use_resource(move || {
        let (name, info, schema_for_query) =
            (name.clone(), for_query.clone(), schema_for_query.clone());
        async move {
            let _ = (st.version)();
            let sort = sort_for_api(&info, &schema_for_query, table.sort_param());
            let q = query(&info, view, (table.size)(), sort);
            items_api::page(st, &name, &q).await
        }
    });
    let body = match data.read().clone() {
        Some(Err(e)) => return rsx! { ErrorAlert { text: e } },
        Some(Ok(v)) => Some(v),
        None => None,
    };
    let rights = Rights::of(&st, &info.name);
    rsx! {
        CollectionHead { info: info.clone(), action: rights.create.then(|| new_action(st, &info)) }
        if rights.read_only() { ReadOnlyNotice { nouns: info.many() } }
        ItemList { info, schema, table, columns, view, body, rights }
    }
}

/// "New article": the form of a new item.
fn new_action(st: AppState, info: &CollectionInfo) -> Action {
    let coll = info.name.clone();
    let go = EventHandler::new(move |_| st.navigate(Route::Items(items::Route::New(coll.clone()))));
    Action::new(&t!("items-item-new", noun = info.one()), "new-item", go).labelled()
}

/// The one line that says the person may only read these items (issue #545).
#[component]
fn ReadOnlyNotice(nouns: String) -> Element {
    rsx! {
        div { class: "list-notice",
            Alert { icon: "eye", title: t!("items-content-read-only", nouns = nouns), role: "status".to_string(), testid: "list-read-only",
                {t!("items-content-read-only-why")} }
        }
    }
}

#[component]
fn ItemList(
    info: CollectionInfo,
    schema: Schema,
    table: Table,
    columns: Vec<Column>,
    view: View,
    body: Option<Loaded>,
    rights: Rights,
) -> Element {
    let st = use_context::<AppState>();
    let doomed = use_signal(Vec::<String>::new);
    let (open_coll, every_coll) = (info.name.clone(), info.name.clone());
    let (items, total, all) = counts(&body);
    let on_select_all = everything::offered(total, items.len()).then(|| {
        EventHandler::new(move |()| everything::select_every(st, every_coll.clone(), view, table))
    });
    rsx! {
        DataTable {
            table,
            rows: rows::rows(&info, &schema, &items, &columns, &headla_core::items::search::terms(&(view.search)())),
            columns,
            loading: body.is_none(),
            selectable: !rights.read_only(), // one who may only read has no use for a selection (issue #545 review)
            on_select_all,
            on_filter: move |field: String| { let mut pick = view.pick; pick.set(Some(field)); },
            bulk: bulk_of(rights),
            on_bulk: move |(action, ids): (String, Vec<String>)| {
                let mut doomed = doomed;
                if action == "delete" && rights.delete { doomed.set(ids); }
            },
            on_open: move |id: String| {
                if let Some(r) = rows::route_of(&open_coll, &id) { st.navigate(r); }
            },
            paging: table.paging(total),
            noun: info.one(),
            nouns: info.many(),
            empty: empty_text(&info, all, rights.create),
            empty_action: rsx! { ClearAll { view, all } },
            testid: "items-table",
            row_testid: "item-row",
            toolbar: rsx! { Toolbar { info: info.clone(), view } },
        }
        DeleteQuestion { info, table, doomed }
    }
}

/// The bulk actions of the page: the bulk bar always offers the export; the delete only to a person who may delete (issue #545).
fn bulk_of(rights: Rights) -> Vec<BulkAction> {
    if rights.delete {
        vec![BulkAction::new("delete", &t!("common-delete")).danger()]
    } else {
        vec![]
    }
}

/// The button of an empty list that takes the search and the filters away, when they hide every item.
#[component]
fn ClearAll(view: View, all: u64) -> Element {
    if all == 0 || ((view.filters)().is_empty() && (view.search)().is_empty()) {
        return rsx! {};
    }
    rsx! {
        div { button { class: "btn btn-filled btn-sm", r#type: "button", "data-testid": "empty-clear",
            onclick: move |_| {
                let (mut filters, mut search, mut page) = (view.filters, view.search, view.page);
                filters.write().clear();
                search.set(String::new());
                page.set(1);
            }, {t!("items-filter-clear-everything")} } }
    }
}

/// The question before the selected items are deleted.
#[component]
fn DeleteQuestion(info: CollectionInfo, table: Table, doomed: Signal<Vec<String>>) -> Element {
    let st = use_context::<AppState>();
    let mut doomed = doomed;
    if doomed().is_empty() {
        return rsx! {};
    }
    let (title, label) = (
        delete_title(&info, doomed().len()),
        t!("items-content-delete-items", nouns = info.many()),
    );
    rsx! {
        Confirm { title, text: t!("items-content-they-will-be-removed-for"), confirm_label: label,
            on_confirm: move |_| {
                let ids = doomed();
                doomed.set(vec![]);
                let mut selection = table.selection;
                delete_selected(st, info.clone(), ids, move || selection.write().clear());
            },
            on_close: move |_| doomed.set(vec![]) }
    }
}

#[cfg(test)]
#[path = "list_tests.rs"]
mod tests;
