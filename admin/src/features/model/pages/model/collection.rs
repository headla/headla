//! One collection's model: fields, relations and settings. A person who may only read the data model reads every card, with no control
//! that changes it (issue #546).

use super::actions;
use super::collection_settings::CollectionSettings;
use super::field_editor::{FieldDraft, FieldEditor};
use super::field_list::FieldsCard;
use super::head;
use super::indexes::IndexesCard;
use super::loss::{collection_loss, field_loss};
use super::relation_list::RelationsCard;
use super::rename::RenameKey;
use crate::app::state::{AppState, Rights};
use crate::components::lucide::CollectionTile;
use crate::components::{Breadcrumbs, Confirm, Crumb, ErrorAlert, PageHead, ReadOnlyNotice};
use crate::features::model;
use crate::features::model::ReservedKey;
use crate::i18n::{isolate, t};
use crate::router::Route;
use dioxus::prelude::*;
use headla_core::model::system::{collection_stays, must_be_renamed};

/// The system resource of the data model: what the page needs and what its controls ask about.
pub const SCHEMA: &str = "headla:schema";

#[component]
pub fn CollectionModel(collection: String) -> Element {
    let st = use_context::<AppState>();
    let schema = st.schema.read().clone().unwrap_or_default();
    let rights = Rights::of(&st, SCHEMA);
    let draft = use_signal(|| None::<FieldDraft>);
    let draft_error = use_signal(String::new);
    let confirm_field = use_signal(|| None::<String>);
    let confirm_coll = use_signal(|| false);
    let Some(info) = schema.collection(&collection).cloned() else {
        return rsx! { ErrorAlert { text: t!("common-there-is-no-collection-called", collection = isolate(&collection)) } };
    };
    rsx! {
        // The breadcrumb names the collection as people do; its key is in the panel and in the card that renames it (issue #341).
        Breadcrumbs { crumbs: vec![Crumb::to(&t!("common-data-model"), Route::Model(model::Route::Index)), Crumb::here(&info.title())] }
        PageHead {
            title: info.title(),
            subtitle: info.description.clone(),
            lead: rsx! { CollectionTile { icon: info.icon.clone(), color: info.color.clone() } },
            more: head::menu(st, rights, &collection, confirm_coll),
        }
        if rights.read_only() {
            ReadOnlyNotice { title: t!("model-model-read-only"), text: t!("common-read-only-why") }
        }
        if must_be_renamed(&collection) { ReservedKey { collection: collection.clone(), here: true } }
        div { class: "stack",
            FieldsCard { info: info.clone(), draft, error: draft_error, confirm: confirm_field, rights }
            IndexesCard { key: "indexes-{collection}", info: info.clone(), rights }
            RelationsCard { collection: collection.clone() }
            CollectionSettings { key: "{collection}", info: info.clone(), locked: !rights.change }
            // Renaming a key changes the data model: not for a person who may only read it (issue #546), nor of `files` (issue #1378), which stays as Headla made it.
            if rights.change && !collection_stays(&collection) {
                div { class: "card", key: "rename-{collection}",
                    RenameKey { collection: collection.clone(), field: None,
                        on_done: move |new: String| st.navigate(Route::Model(model::Route::Collection(new))) }
                }
            }
        }
        Dialogs { collection, draft, draft_error, confirm_field, confirm_coll }
    }
}

/// The field editor and the two questions before a delete, each while it is open.
#[component]
fn Dialogs(
    collection: String,
    draft: Signal<Option<FieldDraft>>,
    draft_error: Signal<String>,
    confirm_field: Signal<Option<String>>,
    confirm_coll: Signal<bool>,
) -> Element {
    let st = use_context::<AppState>();
    let schema = st.schema.read().clone().unwrap_or_default();
    let sql = use_signal(Vec::<String>::new);
    let (mut confirm_field, mut confirm_coll) = (confirm_field, confirm_coll);
    let (del_field, del_coll, save, preview) = (
        collection.clone(),
        collection.clone(),
        collection.clone(),
        collection.clone(),
    );
    rsx! {
        if draft().is_some() {
            FieldEditor {
                draft, error: draft_error, schema: schema.clone(), collection: collection.clone(), sql,
                on_save: move |_| actions::save_field(st, save.clone(), draft, draft_error),
                on_preview: move |_| actions::preview_field(st, preview.clone(), draft, (draft_error, sql)),
            }
        }
        if let Some(f) = confirm_field() {
            Confirm { title: t!("model-model-delete-field"), text: t!("model-model-column-will-be-removed", f = isolate(&f)), confirm_label: t!("model-model-delete-field-2"),
                losses: field_loss(&schema, &collection, &f),
                on_confirm: move |_| actions::delete_field(st, del_field.clone(), confirm_field), on_close: move |_| confirm_field.set(None) }
        }
        if confirm_coll() {
            Confirm { title: t!("model-model-delete-collection"), text: t!("model-model-table-will-be-removed-for", collection = isolate(&collection)),
                losses: collection_loss(&schema, &collection),
                confirm_label: t!("model-model-delete-collection-2"), on_confirm: move |_| actions::delete_collection(st, del_coll.clone(), confirm_coll),
                on_close: move |_| confirm_coll.set(false) }
        }
    }
}
