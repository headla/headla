//! The labels of the items a filter on a link names (issue #1121). The value list of a link offers the first items of the other collection; a
//! filter can name an item beyond them (it came in the address, or the collection is large), so those are looked up by their keys and the
//! chip reads "Author is Mara Lindqvist" whatever the size of the collection. An item the person may not read
//! is offered by its key, so the chip and the value box show the key, and the filter keeps it when another item is chosen; so is an item
//! whose look-up has not answered yet (issue #1165).

use super::chips::Relations;
use super::conditions::{shape_of, values_on, Shape};
use super::filters::Filter;
use super::View;
use crate::app::state::{AppState, CollectionInfo, FieldInfo, Schema};
use crate::features::items::api as items_api;
use dioxus::prelude::*;
use headla_wire::items::Item;

/// The keys to look up, by the key of the link field.
type Keys = Vec<(String, Vec<String>)>;

/// The items as (id, label) choices, in the words of their collection.
fn choices(col: &CollectionInfo, items: &[Item]) -> Vec<(String, String)> {
    items
        .iter()
        .filter_map(|it| Some((it.id()?, col.label_of(it))))
        .collect()
}

/// The (id, label) choices of each link to one item (many-to-one, one-to-one), for the value of a filter and for its chip.
async fn listed(st: AppState, info: CollectionInfo, schema: Schema) -> Relations {
    let mut out = Relations::new();
    for f in info.fields.iter().filter(|f| f.points_at_one()) {
        let rel = f.related.clone().unwrap_or_default();
        let col = schema.collection(&rel).cloned().unwrap_or_default();
        let items = items_api::options(st, &rel, f.relation_limit())
            .await
            .unwrap_or_default();
        out.insert(f.field.clone(), choices(&col, &items));
    }
    out
}

/// The keys `filters` name on the link `f` that are not among its choices, each once, in its one spelling. A text that is no
/// key of the linked collection is left out: the server would refuse the whole look-up for it.
fn unlisted(f: &FieldInfo, filters: &[Filter], listed: &Relations) -> Vec<String> {
    let known = listed.get(&f.field);
    let mut keys: Vec<String> = vec![];
    let named = filters
        .iter()
        .filter(|c| c.field == f.field && shape_of(&c.op) != Shape::None);
    for key in named.flat_map(|c| values_on(c, f)) {
        let is_listed = known.is_some_and(|list| list.iter().any(|(id, _)| *id == key));
        if !is_listed && !keys.contains(&key) && f.link_key(&key).is_some() {
            keys.push(key);
        }
    }
    keys
}

/// What has to be looked up for the chips of `filters`: nothing when every linked item is among the choices.
fn missing(info: &CollectionInfo, filters: &[Filter], listed: &Relations) -> Keys {
    info.fields
        .iter()
        .filter(|f| f.points_at_one())
        .map(|f| (f.field.clone(), unlisted(f, filters, listed)))
        .filter(|(_, keys)| !keys.is_empty())
        .collect()
}

/// `found`, and each of `keys` that is not among them as its own label: the item is gone, the person may not read it, or the look-up failed.
fn with_unread(mut found: Vec<(String, String)>, keys: Vec<String>) -> Vec<(String, String)> {
    for key in keys {
        if !found.iter().any(|(id, _)| *id == key) {
            found.push((key.clone(), key));
        }
    }
    found
}

/// The choices of the missing items, one request for each link; an item that does not come is offered by its key.
async fn looked_up(st: AppState, info: CollectionInfo, schema: Schema, missing: Keys) -> Relations {
    let mut out = Relations::new();
    for (field, keys) in missing {
        let link = info.fields.iter().find(|f| f.field == field);
        let rel = link.and_then(|f| f.related.clone()).unwrap_or_default();
        let col = schema.collection(&rel).cloned().unwrap_or_default();
        let items = items_api::by_keys(st, &rel, &keys)
            .await
            .unwrap_or_default();
        out.insert(field, with_unread(choices(&col, &items), keys));
    }
    out
}

/// The first choices of each link, with the items looked up after them.
fn joined(mut listed: Relations, found: Relations) -> Relations {
    for (field, items) in found {
        let list = listed.entry(field).or_default();
        for item in items {
            if !list.iter().any(|(id, _)| *id == item.0) {
                list.push(item);
            }
        }
    }
    listed
}

/// The choices of each link: the first items of the other collection (none while they are on their way), the items `found` beyond them, and
/// each item `filters` name that is in neither, by its key. So a key is a choice from the start, and switching another one on or off in the
/// value box does not drop it.
fn offered(
    info: &CollectionInfo,
    filters: &[Filter],
    first: Relations,
    found: Relations,
) -> Relations {
    let known = joined(first, found);
    let by_key = missing(info, filters, &known)
        .into_iter()
        .map(|(field, keys)| (field, with_unread(vec![], keys)))
        .collect();
    joined(known, by_key)
}

/// The choices of every link of the collection, for the filter panel and the chips: the first items of the other collection, and the items
/// the filters name beyond them. They are looked up again only when the filters name others.
pub fn use_relations(info: &CollectionInfo, view: View) -> Relations {
    let st = use_context::<AppState>();
    let schema = st.schema.read().clone().unwrap_or_default();
    let (for_list, list_schema) = (info.clone(), schema.clone());
    let first = use_resource(move || listed(st, for_list.clone(), list_schema.clone()));
    let for_missing = info.clone();
    let wanted = use_memo(move || {
        let first = first.read();
        first.as_ref().map_or_else(Keys::new, |list| {
            missing(&for_missing, &(view.filters)(), list)
        })
    });
    let for_found = info.clone();
    let found = use_resource(move || looked_up(st, for_found.clone(), schema.clone(), wanted()));
    let first = first.read().clone().unwrap_or_default();
    let found = found.read().clone().unwrap_or_default();
    offered(info, &(view.filters)(), first, found)
}

#[cfg(test)]
#[path = "linked_tests.rs"]
mod tests;
