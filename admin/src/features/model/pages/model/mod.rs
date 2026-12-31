//! Data model: collections, their fields and relations.

mod actions;
mod collection;
mod collection_form;
mod collection_list;
mod collection_order;
mod collection_settings;
mod convert;
mod default_value;
mod field_actions;
mod field_basics;
mod field_bodies;
mod field_editor;
mod field_kinds;
mod field_list;
mod field_options;
mod field_order;
mod field_rules;
mod full_text_switch;
mod head;
mod index_fields;
mod index_switch;
mod indexes;
mod layout_field;
mod loss;
mod new_collection;
mod order;
mod order_save;
mod own_field_options;
mod place_field;
pub(crate) mod presentation;
mod relation_form;
mod relation_list;
mod rename;
mod rule_condition;
mod search_language;
mod transfer;

pub use collection::{CollectionModel, SCHEMA};

use crate::app::state::{AppState, Rights};
use crate::components::{Action, PageHead, ReadOnlyNotice};
use crate::i18n::t;
use collection_list::CollectionsTable;
use dioxus::prelude::*;
use new_collection::NewCollectionModal;

#[component]
pub fn ModelPage() -> Element {
    let st = use_context::<AppState>();
    let schema = st.schema.read().clone().unwrap_or_default();
    let mut open = use_signal(|| false);
    let importing = use_signal(|| false);
    let rights = Rights::of(&st, SCHEMA);
    rsx! {
        PageHead { icon: "database",
            title: t!("common-data-model"),
            subtitle: t!("model-model-kinds-of-content"),
            action: rights.create.then(|| Action::new(&t!("model-model-create-collection"), "new-collection", EventHandler::new(move |_| open.set(true))).labelled()),
            transfer::TransferButtons { may_make: rights.create, importing }
        }
        if rights.read_only() {
            ReadOnlyNotice { title: t!("model-model-read-only"), text: t!("common-read-only-why") }
        }
        CollectionsTable { schema, reorder: rights.change }
        if open() {
            NewCollectionModal { open }
        }
        if importing() {
            transfer::ImportModal { open: importing }
        }
    }
}
