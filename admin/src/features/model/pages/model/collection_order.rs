//! The collections in the order a person drags them into, in the list of the data model (issue #490). The list is in the order of the
//! sidebar: the collections on their own first, then each folder. A collection dropped is in the folder of the row it lands beside (on its
//! own at the top), so dragging it into or out of a folder is dropping it there. The whole new order goes out as one save.

use super::order_save::save_latest;
use crate::app::shell::groups::folders_with_files as folders;
use crate::app::state::{AppState, CollectionInfo};
use crate::components::data_table::{row_id, Table};
use crate::components::{in_whole, use_sortable, Axis, Config, Dropped, Sortable};
use crate::features::model::api as model_api;
use dioxus::prelude::*;
use headla_wire::model_order::{CollectionOrder, CollectionPlace};

/// The collections in the order of a drop, and the folder the one that moved is in now (the others keep theirs).
pub type Places = Vec<(String, Option<String>)>;

/// The collections as the sidebar lists them: those on their own, then each folder, each in the order of the collections (the files too:
/// the list of the data model shows every collection, issue #1847).
pub fn sidebar_order(collections: &[CollectionInfo]) -> Vec<CollectionInfo> {
    folders(collections)
        .into_iter()
        .flat_map(|f| f.collections)
        .cloned()
        .collect()
}

/// `collections` as the order just dropped says (kept until the server has answered), else as they are.
pub fn arranged(collections: &[CollectionInfo], pending: Option<&Places>) -> Vec<CollectionInfo> {
    let mut list = sidebar_order(collections);
    let Some(places) = pending else { return list };
    let at = |c: &CollectionInfo| {
        places
            .iter()
            .position(|(n, _)| *n == c.name)
            .unwrap_or(usize::MAX)
    };
    list.sort_by_key(at);
    for c in &mut list {
        if let Some((_, Some(group))) = places.iter().find(|(n, _)| *n == c.name) {
            c.group = group.clone();
        }
    }
    list
}

/// The places after `moved` is dropped: the list shown (`shown`, a part of `all` when a search narrows it) is now in the order `now`.
/// `moved` is in the folder of the row it lands beside (at the top: on its own, unless it was in that folder): the one below it when it came from further down (so it can be the first of its
/// folder), the one above it when it came from further up (so it can be the last of its folder, or go into the next one).
pub fn dropped(all: &[CollectionInfo], shown: &[String], now: &[String], moved: &str) -> Places {
    let names: Vec<String> = all.iter().map(|c| c.name.clone()).collect();
    let whole = in_whole(&names, shown, now);
    let from = names.iter().position(|n| n == moved).unwrap_or(0);
    let at = whole.iter().position(|n| n == moved).unwrap_or(0);
    let beside = if at < from {
        whole.get(at + 1)
    } else {
        at.checked_sub(1).and_then(|i| whole.get(i))
    };
    let group_of = |n: &str| {
        all.iter()
            .find(|c| c.name == n)
            .map(|c| c.group.trim().to_string())
            .unwrap_or_default()
    };
    let near = beside.map(|n| group_of(n)).unwrap_or_default();
    // The top place has a neighbour below only: the collection joins its folder only when it was in it already, otherwise it is on its
    // own (so a list of folders only still has a way out of a folder). The bottom place joins the folder above, as a row between two does.
    let group = if at == 0 && near != group_of(moved) {
        String::new()
    } else {
        near
    };
    whole
        .into_iter()
        .map(|n| {
            let g = (n == moved).then(|| group.clone());
            (n, g)
        })
        .collect()
}

/// Save the places with one request. The order shows at once (`pending`) until the server has answered; a refused save puts the stored
/// order back and says why.
fn save(st: AppState, places: Places, pending: Signal<Option<Places>>) {
    save_latest(st, "collections".into(), pending, places, move |places| {
        let body = CollectionOrder {
            collections: places
                .into_iter()
                .map(|(collection, group)| CollectionPlace { collection, group })
                .collect(),
        };
        async move { model_api::order_collections(st, &body).await }
    });
}

/// The sortable list of the collections `shown`; `all` is every collection in the order shown.
pub fn use_collection_sortable(
    all: &[CollectionInfo],
    shown: &[CollectionInfo],
    table: Table,
    pending: Signal<Option<Places>>,
) -> Sortable {
    let st = use_context::<AppState>();
    let (all, names): (Vec<CollectionInfo>, Vec<String>) =
        (all.to_vec(), shown.iter().map(|c| c.name.clone()).collect());
    let was = names.clone();
    use_sortable(Config {
        labels: shown.iter().map(CollectionInfo::title).collect(),
        prefix: row_id(&table.list.read(), ""),
        ids: names,
        axis: Axis::Vertical,
        locked: 0,
        on_drop: EventHandler::new(move |d: Dropped| {
            save(st, dropped(&all, &was, &d.order, &d.id), pending)
        }),
    })
}

#[cfg(test)]
#[path = "collection_order_tests.rs"]
mod tests;
