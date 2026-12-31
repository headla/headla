//! The add / edit field dialog.

use super::convert::ConvertToOneToOne;
use super::default_value::DefaultValue;
use super::field_basics::{FieldLabel, NewFieldBasics};
use super::field_rules::{FormulaField, RulesTab};
use super::full_text_switch::FullTextSwitch;
use super::index_switch::IndexSwitch;
use super::layout_field::LayoutField;
use super::own_field_options::OwnFieldOptions;
use super::place_field::PlaceField;
use super::presentation::sample::{control_place, default_control, default_format};
use super::presentation::PresentationEditor;
use super::rename::RenameKey;
use crate::app::state::{FieldInfo, Schema};
use crate::components::{ErrorAlert, Modal, SqlPreview, Switch, Tabs, TextField};
use crate::i18n::{isolate, t};
use dioxus::prelude::*;
use headla_core::model::recipes;
use headla_core::model::system::field_stays;
use headla_core::Place;
use serde_json::Value;

#[derive(Clone, PartialEq, Default)]
pub struct FieldDraft {
    /// The field being changed; None for a new field.
    pub editing: Option<String>,
    pub name: String,
    /// The kind picked first (`field_kinds`): empty when none was.
    pub picked: String,
    pub kind: String,
    pub related: String,
    /// For a one-to-many: the field on the many side that points back.
    pub rel_field: String,
    /// For a many-to-many: the junction collection (empty: the suggested name).
    pub junction: String,
    /// For a one-to-many or many-to-many: what this collection calls the field that shows the other side (empty: none).
    pub alias: String,
    /// For a one-to-one: what happens to the link when the target is deleted (empty: the default).
    pub on_delete: String,
    pub required: bool,
    pub unique: bool,
    /// An index on the field alone (issue #222).
    pub index: bool,
    pub hidden: bool,
    /// Does the search box of the list look in the field? None: what its type and its being hidden give (`searchable_by_default`).
    pub searchable: Option<bool>,
    /// Is a long text also found by its words, through an index (issue #293)? Off for a new field.
    pub full_text: bool,
    pub readonly: bool,
    pub choices: String,
    pub default: String,
    pub help_text: String,
    /// What the admin calls the field (empty: its key written as words).
    pub label: String,
    /// The control chosen; empty is the one the data type gives.
    pub control: String,
    pub control_options: Value,
    /// The format chosen; empty is the one the data type gives.
    pub format: String,
    pub format_options: Value,
    /// Where the item form puts the field when it is not where its control puts it (issue #495); None: the control's place.
    pub place: Option<Place>,
    /// How much of a row of the item form the field takes (issue #284); None: as its control needs.
    pub width: Option<headla_core::Width>,
    /// The heading of the section that starts at this field (empty: none) and whether a person may fold it.
    pub section: String,
    pub collapsible: bool,
    /// The formula that works the value out (issue #95); empty: none.
    pub formula: String,
    /// The form rules of the field (issue #95).
    pub rules: Vec<headla_core::items::rules::Rule>,
}

/// Is a field of this draft searched when nobody said: yes, unless it is hidden or holds JSON (which can hold anything, a token among it).
pub fn searchable_by_default(d: &FieldDraft) -> bool {
    !d.hidden && d.kind != "json"
}

fn default_text(v: &Value) -> String {
    match v {
        Value::Null => String::new(),
        Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

impl FieldDraft {
    /// The Hidden switch: hiding a field switches its search off as well (as the server does); a new field that follows its default needs no
    /// change, since its default is off when hidden. Showing it again leaves the search switch as it is.
    pub fn set_hidden(&mut self, hidden: bool) {
        self.hidden = hidden;
        if hidden && self.searchable.is_some() {
            self.searchable = Some(false);
        }
    }

    /// Does the draft change a field every file has, which stays as Headla made it but for its words and its look (issues #1447 and #1522)?
    pub fn stays_in(&self, collection: &str) -> bool {
        let editing = self.editing.as_deref();
        editing.is_some_and(|field| field_stays(collection, field))
    }

    /// A draft for changing an existing field.
    pub fn editing(f: &FieldInfo) -> FieldDraft {
        FieldDraft {
            editing: Some(f.field.clone()),
            name: f.field.clone(),
            picked: String::new(),
            kind: f.kind.clone(),
            related: f.related.clone().unwrap_or_default(),
            rel_field: String::new(),
            junction: String::new(),
            alias: String::new(),
            on_delete: String::new(),
            required: f.required,
            unique: f.unique,
            index: f.indexed,
            hidden: f.hidden,
            searchable: Some(f.searchable),
            full_text: f.full_text,
            readonly: f.readonly,
            choices: f.choices.join(", "),
            default: default_text(&f.default_value),
            help_text: f.help_text.clone(),
            label: f.label.clone(),
            control: chosen(&f.control, default_control(&f.kind, !f.choices.is_empty())),
            control_options: f.control_options.clone(),
            format: chosen(&f.format, default_format(&f.kind, !f.choices.is_empty())),
            format_options: f.format_options.clone(),
            place: (f.place != control_place(&f.control)).then_some(f.place),
            width: f.width,
            section: f.section.clone().unwrap_or_default(),
            collapsible: f.collapsible,
            formula: f.formula.clone().unwrap_or_default(),
            rules: f.rules.clone(),
        }
    }
}

/// The name of a control or format when it is not the default of the type (the default is saved as "").
fn chosen(name: &str, default: &str) -> String {
    if name == default {
        String::new()
    } else {
        name.to_string()
    }
}

/// What the title calls the field: its label, else its key written as words ("in_stock" is "In stock").
pub fn shown_name(d: &FieldDraft) -> String {
    match d.label.trim() {
        "" => headla_core::title_case(&d.name),
        label => label.to_string(),
    }
}

/// Change one part of the draft (the field sheet and its parts share it).
pub fn edit(mut draft: Signal<Option<FieldDraft>>, f: impl FnOnce(&mut FieldDraft)) {
    if let Some(x) = draft.write().as_mut() {
        f(x);
    }
}

#[component]
pub fn FieldEditor(
    draft: Signal<Option<FieldDraft>>,
    error: Signal<String>,
    schema: Schema,
    collection: String,
    sql: Signal<Vec<String>>,
    on_save: EventHandler<()>,
    on_preview: EventHandler<()>,
) -> Element {
    let mut draft = draft;
    let tab = use_signal(|| "settings".to_string());
    let Some(d) = draft() else { return rsx! {} };
    let title = match &d.editing {
        Some(_) => t!("model-model-edit-field", name = isolate(&shown_name(&d))),
        None => t!("common-add-field").to_string(),
    };
    let stays = d.stays_in(&collection);
    let key_stays = stays
        || (schema.collection(&collection))
            .zip(d.editing.as_deref())
            .is_some_and(|(c, field)| c.is_link_order(field));
    let makes_field = d.editing.is_some()
        || recipes::kind(&d.kind).is_none_or(|r| r.adds_field_to_owner() && !r.through_relations());
    rsx! {
        Modal { title, on_close: move |_| draft.set(None), testid: "field-modal", side: true,
            if !error().is_empty() { ErrorAlert { text: error() } }
            if d.editing.is_none() { NewFieldBasics { draft, schema: schema.clone(), collection: collection.clone() } } else if !stays { FieldLabel { draft } }
            if stays { OwnFieldOptions { draft, schema: schema.clone() } }
            if makes_field && !stays {
                Tabs { tabs: vec![("settings".to_string(), t!("model-model-tab-settings")), ("rules".to_string(), t!("model-model-tab-rules"))], active: tab, prefix: "field-tab", testid: "field-tabs" }
            }
            if makes_field && !stays && tab() == "rules" { RulesTab { draft, fields: readable_fields(&schema, &collection), texts: text_fields(&schema, &collection) } }
            if makes_field && !stays && tab() != "rules" { FieldOptions { draft, schema: schema.clone(), collection: collection.clone() } }
            if d.editing.is_some() && d.kind == "m2o" { ConvertToOneToOne { draft, collection: collection.clone() } }
            if let Some(field) = d.editing.clone().filter(|f| f != "id" && !key_stays) {
                div { style: "border-top:1px solid var(--gray-2); padding-top:1rem",
                    RenameKey { collection: collection.clone(), field: Some(field), on_done: move |_| draft.set(None) }
                }
            }
            if !sql().is_empty() { SqlPreview { sql: sql() } }
            div { class: "modal-foot",
                button { class: "btn btn-default", onclick: move |_| draft.set(None), {t!("common-cancel")} }
                if d.editing.is_none() {
                    button { class: "btn btn-default", "data-testid": "field-preview", onclick: move |_| on_preview.call(()), {t!("common-preview-sql")} }
                }
                button { class: "btn btn-filled", "data-testid": "field-save", onclick: move |_| on_save.call(()), {t!("model-model-save-field")} }
            }
        }
    }
}

/// The options of a field: choices, how it is edited and shown, default, help text and the switches.
#[component]
fn FieldOptions(draft: Signal<Option<FieldDraft>>, schema: Schema, collection: String) -> Element {
    let Some(d) = draft() else { return rsx! {} };
    // The collection's name as a title ("Articles"), or its key written as words when it has no plural name.
    let nouns = schema
        .collection(&collection)
        .map(|c| c.plural.trim().to_string())
        .filter(|p| !p.is_empty())
        .unwrap_or_else(|| collection.replace('_', " "));
    let nouns = headla_core::title_case(&nouns);
    let language = schema
        .collection(&collection)
        .map(|c| c.search_language.clone())
        .unwrap_or_default();
    rsx! {
        if d.kind == "string" || d.kind == "json" {
            TextField { label: t!("model-model-choices-label"), testid: "field-choices", value: d.choices.clone(), placeholder: t!("model-model-draft-published"), description: t!("model-model-optional-comma-separated-dropdowns-radio"),
                oninput: move |v| edit(draft, |x| x.choices = v) }
        }
        PresentationEditor { draft, schema }
        PlaceField { draft }
        LayoutField { draft }
        FormulaField { draft }
        div { class: "grid-2",
            DefaultValue { draft }
            TextField { label: t!("model-model-help-text"), placeholder: t!("model-model-help-text-hint"), value: d.help_text.clone(), oninput: move |v| edit(draft, |x| x.help_text = v) }
        }
        IndexSwitch { draft }
        // Two columns with shared edges: each switch starts the column of the one above it (issue #105).
        div { class: "switch-grid",
            Switch { label: t!("model-model-required"), checked: d.required, onchange: move |b| edit(draft, |x| x.required = b) }
            Switch { label: t!("model-model-unique"), checked: d.unique, onchange: move |b| edit(draft, |x| { x.unique = b; if b { x.index = false } }) }
            Switch { label: t!("model-model-hidden-in-tables"), checked: d.hidden, testid: "field-hidden", onchange: move |b| edit(draft, |x| x.set_hidden(b)) }
            Switch { label: t!("model-model-read-only-in-the-form"), checked: d.readonly, onchange: move |b| edit(draft, |x| x.readonly = b) }
        }
        // Full width, with its hint under it, like Index (issue #105).
        div { class: "stack", style: "gap:2px",
            Switch { label: t!("model-model-searchable"), checked: d.searchable.unwrap_or_else(|| searchable_by_default(&d)), testid: "field-searchable", onchange: move |b| edit(draft, |x| x.searchable = Some(b)) }
            div { class: "description", {t!("model-model-searchable-hint", nouns = isolate(&nouns))} }
        }
        FullTextSwitch { draft, language }
    }
}

/// The keys of the fields of the collection that hold text (or a date, which an expression compares as text).
fn text_fields(schema: &Schema, collection: &str) -> Vec<String> {
    use headla_core::model::types::FilterClass;
    let text = |kind: &str| {
        headla_core::FieldType::from_api(kind)
            .is_some_and(|t| matches!(t.filter_class(), FilterClass::Text | FilterClass::Date))
    };
    schema
        .collection(collection)
        .map(|c| {
            c.fields
                .iter()
                .filter(|f| text(&f.kind))
                .map(|f| f.field.clone())
                .collect()
        })
        .unwrap_or_default()
}

/// The (key, label) of the fields of the collection a rule's condition may read: those that hold a value of their own.
fn readable_fields(schema: &Schema, collection: &str) -> Vec<(String, String)> {
    schema
        .collection(collection)
        .map(|c| {
            c.fields
                .iter()
                .filter(|f| !f.holds_many())
                .map(|f| (f.field.clone(), f.title()))
                .collect()
        })
        .unwrap_or_default()
}
