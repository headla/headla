//! The items that a draft links to, by name (issue #1936). The notice of a draft and the form that schedules its publish tell each linked item apart
//! from every other one: an item that the field does not offer is looked up by its key, and one whose name can't be had is said to be so, with its key.
//! Until that is known the draft is not published, because the person has not had the link before them.

use super::relation_choices::relation_options;
use crate::app::state::{AppState, CollectionInfo, FieldInfo, Schema};
use crate::features::items::api as items_api;
use crate::i18n::{isolate, t};
use crate::presentation::shared::Offered;
use dioxus::prelude::*;
use headla_core::Key;
use headla_wire::versions::Draft;
use std::collections::HashMap;

/// What the linked items of a draft are called, by the field that holds the link; None while they are read.
pub type LinkNames = Option<HashMap<String, String>>;

/// The links that `draft` holds: the field and the key of the item.
fn links_of(info: &CollectionInfo, draft: &Draft) -> Vec<(FieldInfo, String)> {
    let links = info.fields.iter().filter(|f| f.points_at_one());
    links
        .filter_map(|f| {
            let key = Key::read_value(draft.data.get(&f.field)?)?;
            Some((f.clone(), key.to_string()))
        })
        .collect()
}

/// `#7`: the key of an item beside words that do not tell it apart.
fn number(key: &str) -> String {
    isolate(&format!("#{key}"))
}

/// What the item `key` that `f` links to is called: as the form names it among what it `offered`, else as it is looked up. Nothing says that the
/// name of an item that was looked up is the only one of its kind, so its key stands beside it.
async fn name(
    st: AppState,
    (f, key): &(FieldInfo, String),
    offered: &Offered,
    schema: &Schema,
) -> String {
    let unread = || t!("items-draft-link-unread", key = number(key));
    if offered.failure().is_some() {
        return unread();
    }
    if let Some((_, label)) = offered.pairs().iter().find(|(id, _)| id == key) {
        return label.clone();
    }
    let rel = f.related.clone().unwrap_or_default();
    let found = items_api::by_keys(st, &rel, std::slice::from_ref(key)).await;
    let Ok(found) = found else {
        return unread();
    };
    let Some(item) = found.first() else {
        return t!("items-draft-link-unseen", key = number(key));
    };
    let linked = schema.collection(&rel).cloned().unwrap_or_default();
    match linked.label_of(item) {
        label if label == format!("#{key}") => label,
        label => format!("{label} ({})", number(key)),
    }
}

/// The names of `links`, all asked for at the same time.
async fn names(st: AppState, links: &[(FieldInfo, String)]) -> HashMap<String, String> {
    let schema = st.schema.peek().clone().unwrap_or_default();
    let info = CollectionInfo {
        fields: links.iter().map(|(f, _)| f.clone()).collect(),
        ..CollectionInfo::default()
    };
    let offered = relation_options(st, info, schema.clone()).await.options;
    let asks = links.iter().map(|link| {
        let (offered, schema) = (offered.get(&link.0.field).cloned(), &schema);
        async move {
            let offered = offered.unwrap_or_default();
            (link.0.field.clone(), name(st, link, &offered, schema).await)
        }
    });
    let found = futures_util::future::join_all(asks).await;
    found.into_iter().collect()
}

/// The names of what `draft` links to, read again when it links to something else. Names of an earlier draft are never given for it.
pub fn use_link_names(info: &CollectionInfo, draft: Option<&Draft>) -> LinkNames {
    let st = use_context::<AppState>();
    let links = draft.map(|d| links_of(info, d)).unwrap_or_default();
    let asked = links.clone();
    let read = use_resource(use_reactive!(|(asked,)| async move {
        let found = names(st, &asked).await;
        (asked, found)
    }));
    if links.is_empty() {
        return Some(HashMap::new());
    }
    let read = read.read();
    let current = read.as_ref().filter(|(asked, _)| *asked == links);
    current.map(|(_, found)| found.clone())
}

#[cfg(test)]
#[path = "draft_links_tests.rs"]
pub mod tests;
