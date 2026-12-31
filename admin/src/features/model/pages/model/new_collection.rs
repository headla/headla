//! The "New collection" side sheet (issue #281): the label first, the key made from it (and editable), the description, the icon and the colour,
//! each in a component of its own. What is wrong is said at the field as it is typed, and Create waits until nothing is wrong. The SQL that
//! makes the collection is behind "Advanced", for those who want to read it first.

use super::collection_form::{key_of, key_problem, label_problem};
use crate::app::state::AppState;
use crate::components::lucide::{ColorPicker, IconPicker};
use crate::components::{Disclosure, ErrorAlert, Modal, RadioGroup, SqlPreview, Switch, TextField};
use crate::features::model;
use crate::features::model::api as model_api;
use crate::i18n::{isolate, t};
use crate::router::Route;
use crate::util::late::set_if_alive;
use dioxus::prelude::*;
use headla_wire::model_change::{
    CollectionChange, CollectionMetaChange, NewCollection, NewCollectionMeta,
};
use headla_wire::model_field::{FieldBody, FieldMetaBody, FieldMetaChange};

/// `date_created` / `date_updated` fields Headla fills in.
fn date_fields() -> Vec<FieldBody> {
    [
        ("date_created", "date-created"),
        ("date_updated", "date-updated"),
    ]
    .iter()
    .map(|(field, kind)| FieldBody {
        field: field.to_string(),
        field_type: Some("dateTime".into()),
        meta: FieldMetaBody {
            kind: Some(vec![kind.to_string()]),
            set: FieldMetaChange {
                readonly: Some(true),
                hidden: Some(true),
                ..FieldMetaChange::default()
            },
        },
        schema: None,
    })
    .collect()
}

/// What the form holds: one value for the whole form, read by the preview and by Create.
#[derive(Clone, PartialEq)]
struct Form {
    key: String,
    label: String,
    icon: String,
    color: String,
    description: String,
    is_single: bool,
    dates: bool,
    id_type: String,
}

impl Form {
    /// An empty form: the dates on, the default ID type chosen.
    fn new() -> Self {
        Form {
            key: String::new(),
            label: String::new(),
            icon: String::new(),
            color: String::new(),
            description: String::new(),
            is_single: false,
            dates: true,
            id_type: model::id_types::DEFAULT.to_string(),
        }
    }

    fn body(&self) -> NewCollection {
        NewCollection {
            collection: self.key.trim().to_string(),
            meta: NewCollectionMeta {
                icon: self.icon.clone(),
                color: self.color.clone(),
                description: self.description.clone(),
                is_single: self.is_single,
                id_type: self.id_type.clone(),
                // The search language is chosen in the collection's settings (issue #293).
                search_language: String::new(),
            },
            fields: if self.dates { date_fields() } else { vec![] },
        }
    }

    /// The change that gives the new collection its label (the creation has no label).
    fn labelled(&self) -> CollectionChange {
        CollectionChange {
            meta: CollectionMetaChange {
                icon: Some(self.icon.clone()),
                color: Some(self.color.clone()),
                description: Some(self.description.clone()),
                label: Some(self.label.trim().to_string()),
                ..CollectionMetaChange::default()
            },
        }
    }

    /// The label typed: the key follows the label until it is written by hand.
    fn set_label(&mut self, v: String) {
        if self.key.is_empty() || self.key == key_of(&self.label) {
            self.key = key_of(&v);
        }
        self.label = v;
    }
}

/// Show the SQL that would make the collection, or what is wrong with it.
fn preview(st: AppState, body: NewCollection, sql: Signal<Vec<String>>, error: Signal<String>) {
    model_api::show_preview(st, "/collections".into(), body, (sql, error));
}

/// Make the collection, give it its label, close the sheet and open the new collection; or say what went wrong.
fn create(st: AppState, made: Form, open: Signal<bool>, error: Signal<String>) {
    let name = made.key.trim().to_string();
    dioxus::core::spawn_forever(async move {
        match model_api::create_collection(st, &made.body()).await {
            Ok(_) => {
                if !made.label.trim().is_empty() {
                    let _ = model_api::update_collection(st, &name, &made.labelled()).await;
                }
                set_if_alive(open, false);
                st.notify(
                    t!("model-model-collection-created", n = isolate(&name)),
                    false,
                );
                st.reload_schema().await;
                st.navigate(Route::Model(model::Route::Collection(name)));
            }
            Err(e) => {
                set_if_alive(error, e);
            }
        }
    });
}

/// The ID type of the new collection (issue #286): a hint that a later change only affects new items, then one choice for each ID
/// type of the registry, each with its line of help; the one a person types is off for a `single` item (issue #1015).
#[component]
fn IdTypeChoice(value: String, single: bool, onchange: EventHandler<String>) -> Element {
    rsx! {
        div { class: "field", "data-testid": "collection-id-type",
            div { class: "label", id: "collection-id-type-label", {t!("model-model-id-type")} }
            RadioGroup { label: t!("model-model-id-type"), value, testid: "collection-id-type-choice",
                options: model::id_types::options(single), onchange: move |v: String| onchange.call(v) }
            div { class: "description", "data-testid": "collection-id-type-hint", {model::id_types::swap_hint()} }
        }
    }
}

/// The icon and the colour of the new collection.
#[component]
fn Looks(form: Signal<Form>) -> Element {
    let mut form = form;
    let (icon, color) = (form.read().icon.clone(), form.read().color.clone());
    rsx! {
        div { class: "field",
            div { class: "label", {t!("common-icon")} }
            IconPicker { icon, color: color.clone(), on_icon: move |n| form.write().icon = n }
        }
        div { class: "field",
            div { class: "label", {t!("common-colour")} }
            ColorPicker { color, on_color: move |c| form.write().color = c }
        }
    }
}

/// "Advanced": the SQL that makes the collection, shown on request.
#[component]
fn Advanced(form: Signal<Form>, sql: Signal<Vec<String>>, error: Signal<String>) -> Element {
    let st = use_context::<AppState>();
    rsx! {
        Disclosure { label: t!("common-advanced"), testid: "collection-advanced",
            p { class: "dimmed small", style: "margin:0 0 0.5rem", {t!("model-model-advanced-sql-help")} }
            button { class: "btn btn-default btn-sm", r#type: "button", "data-testid": "collection-preview",
                onclick: move |_| preview(st, form.read().body(), sql, error), {t!("common-preview-sql")} }
            if !sql().is_empty() { SqlPreview { sql: sql() } }
        }
    }
}

#[component]
pub fn NewCollectionModal(open: Signal<bool>) -> Element {
    let st = use_context::<AppState>();
    let mut open = open;
    let mut form = use_signal(Form::new);
    let error = use_signal(String::new);
    let sql = use_signal(Vec::<String>::new);
    let taken: Vec<String> = st
        .schema
        .read()
        .as_ref()
        .map(|s| s.collections.iter().map(|c| c.name.clone()).collect())
        .unwrap_or_default();
    let now = form();
    // Nothing is said while the form is empty; Create waits all the same.
    let typed = !now.key.is_empty() || !now.label.is_empty();
    let key_message = key_problem(now.key.trim(), &taken);
    let label_message = label_problem(&now.label);
    let not_single = model::id_types::not_single(&now.id_type);
    let ready = key_message.is_none() && label_message.is_none() && typed;
    rsx! {
        Modal { title: t!("model-model-new-collection"), on_close: move |_| open.set(false), testid: "collection-modal", side: true,
            if !error().is_empty() { ErrorAlert { text: error() } }
            TextField { label: t!("common-label"), value: now.label.clone(), testid: "collection-label", max_length: 100,
                placeholder: t!("model-model-collection-label-placeholder"),
                error: label_message.unwrap_or_default(), oninput: move |v: String| form.write().set_label(v) }
            TextField { label: t!("model-model-collection-key"), value: now.key.clone(), required: true, placeholder: "products",
                description: t!("model-model-key-help"), testid: "collection-name",
                error: if typed { key_message.unwrap_or_default() } else { String::new() },
                oninput: move |v: String| form.write().key = v }
            TextField { label: t!("common-description"), value: now.description.clone(), testid: "collection-description",
                placeholder: t!("model-model-collection-description-placeholder"), oninput: move |v| form.write().description = v }
            IdTypeChoice { value: now.id_type.clone(), single: now.is_single, onchange: move |v| form.write().id_type = v }
            Looks { form }
            Switch { label: t!("model-model-single-item-for-settings-like"), checked: now.is_single, testid: "collection-single",
                disabled: !not_single.is_empty(), description: not_single, onchange: move |b| form.write().is_single = b }
            Switch { label: t!("model-model-track-created-and-updated-dates"), checked: now.dates, onchange: move |b| form.write().dates = b }
            Advanced { form, sql, error }
            div { class: "modal-foot",
                button { class: "btn btn-default", r#type: "button", onclick: move |_| open.set(false), {t!("common-cancel")} }
                button { class: "btn btn-filled", r#type: "button", "data-testid": "collection-create", disabled: !ready,
                    onclick: move |_| create(st, form(), open, error), {t!("model-model-create")} }
            }
        }
    }
}
