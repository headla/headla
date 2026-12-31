//! The indexes card of a collection (issue #222): the indexes on several fields, with Add (a dialog that picks the fields in order and
//! shows the SQL first) and Delete. An index on one field is the "Index" switch of the field, shown in the field list. Add needs `insert` on
//! the data model and Delete `delete` (issue #546).

use super::index_fields;
use crate::app::state::{AppState, CollectionInfo, FieldInfo, Rights};
use crate::components::data_table::{use_table, Column, DataTable, Row};
use crate::components::{icons, Confirm, Disclosure, ErrorAlert, Modal, SelectField, SqlPreview};
use crate::features::model::api as model_api;
use crate::i18n::{isolate, t};
use crate::util::late::set_if_alive;
use dioxus::prelude::*;
use headla_core::FieldType;
use headla_wire::model::Index;

/// The columns; the Delete buttons' column only for a person who may delete indexes.
fn columns(deletes: bool) -> Vec<Column> {
    vec![
        Column::new("fields", &t!("model-model-fields-in-order"))
            // The header is the longer of the two words and has its arrow and menu button: it takes the larger share of the free room, so
            // it is not cut while the name column has room to spare (issue #1061).
            .min(240)
            .grow(),
        // Not drawn on a phone: its title does not fit over the narrow column (issue #468); the name stays in the row's details.
        Column::new("name", &t!("model-model-name-in-database"))
            .min(240)
            .grow()
            .hidden_on_phone(),
    ]
    .into_iter()
    .chain(deletes.then(|| Column::new("actions", "").min(120)))
    .collect()
}

/// The fields an index on several fields may use: those with a column of a type an index helps, not the primary key.
pub fn choices(info: &CollectionInfo) -> Vec<(String, String)> {
    info.fields
        .iter()
        .filter(|f| !f.primary && FieldType::from_api(&f.kind).is_some_and(FieldType::indexable))
        .map(|f| (f.field.clone(), f.title()))
        .collect()
}

/// The fields picked in the boxes, in order, leaving out the empty ones.
pub fn picked(boxes: &[String]) -> Vec<String> {
    index_fields::chosen(boxes)
}

/// The fields of an index as the person reads them: `Status, Views`, each by its label.
pub fn labels_text(info: &CollectionInfo, index: &Index) -> String {
    let label = |key: &String| match info.fields.iter().find(|f| &f.field == key) {
        Some(f) => f.title(),
        None => FieldInfo {
            field: key.clone(),
            ..Default::default()
        }
        .title(),
    };
    index
        .fields
        .iter()
        .map(label)
        .collect::<Vec<_>>()
        .join(", ")
}

fn row(info: &CollectionInfo, index: &Index, ask: Signal<Option<String>>) -> Row {
    let (name, labels) = (index.name.clone(), labels_text(info, index));
    let stays = info.index_keeps_link_order(&index.name);
    let (shown, shown_name, drop_name) = (labels.clone(), name.clone(), name.clone());
    // Word for word what the cell shows: the table gives a cell whose text differs from what it shows a tooltip.
    let said = match stays {
        true => format!("{labels}\n{}", t!("model-model-index-keeps-link-order")),
        false => labels.clone(),
    };
    let mut ask = ask;
    Row {
        id: name.clone(),
        cells: vec![
            rsx! {
                // The server refuses to drop the index that keeps the order of a junction's links (issue #1980): the reason under the
                // fields, not a button; the row grows to hold it (`.index-reason` in data-table.css).
                if stays {
                    span { class: "index-fields", span { style: "font-weight:600", "{shown}" }
                        span { class: "dimmed small index-reason", "data-testid": "index-stays", {t!("model-model-index-keeps-link-order")} }
                    }
                } else {
                    span { style: "font-weight:600", "{shown}" }
                }
            },
            rsx! { span { class: "mono dimmed", "{shown_name}" } },
            rsx! {
                if !stays {
                    div { class: "row row-end",
                        button {
                            class: "btn btn-danger btn-sm", r#type: "button",
                            "aria-label": t!("model-model-delete-index-on", text = isolate(&labels)), "data-testid": "index-delete",
                            onclick: move |_| ask.set(Some(drop_name.clone())),
                            {icons::icon("trash", 16)} {t!("common-delete")}
                        }
                    }
                }
            },
        ],
        text: vec![said, name.clone(), String::new()],
        title: labels_text(info, index),
        shown: vec![],
        details: vec![(t!("common-name"), name)],
        open: None,
        changes: vec![],
    }
}

/// Show the SQL of an index on `fields` of `coll`, or why there is none.
fn preview_index(
    st: AppState,
    coll: String,
    fields: Vec<String>,
    (error, sql): (Signal<String>, Signal<Vec<String>>),
) {
    let body = headla_wire::model_change::NewIndex { fields };
    model_api::show_preview(st, format!("/indexes/{coll}"), body, (sql, error));
}

/// Make the index on `fields` of `coll`; the dialog closes when it is made and says why when it is not.
fn create_index(
    st: AppState,
    coll: String,
    fields: Vec<String>,
    (open, error): (Signal<bool>, Signal<String>),
) {
    dioxus::core::spawn_forever(async move {
        match model_api::create_index(st, &coll, &fields).await {
            Ok(_) => {
                set_if_alive(open, false);
                st.notify(t!("model-model-index-made"), false);
                st.reload_schema().await;
            }
            Err(e) => {
                set_if_alive(error, e);
            }
        }
    });
}

/// What the person calls the field in box `i`: its label, or "Field n" while the box is empty.
fn dropped_label(all: &[(String, String)], value: &str, i: usize) -> String {
    all.iter().find(|(v, _)| v == value).map_or_else(
        || t!("model-model-index-field-number", n = i + 1).to_string(),
        |(_, l)| l.clone(),
    )
}

/// The boxes of the fields of a new index, in order, each after the first with a button that takes it out.
#[component]
fn IndexBoxes(all: Vec<(String, String)>, boxes: Signal<Vec<String>>) -> Element {
    let mut boxes = boxes;
    let held = boxes();
    let none = (String::new(), t!("model-model-none").to_string());
    rsx! {
        for i in 0..held.len() {
            div { key: "{i}", class: "index-box",
                SelectField {
                    label: t!("model-model-index-field-number", n = i + 1), value: held[i].clone(),
                    options: std::iter::once(none.clone()).chain(index_fields::options_for(&all, &held, i)).collect::<Vec<_>>(),
                    testid: "index-field-{i}",
                    onchange: move |v: String| boxes.write()[i] = v,
                }
                if i > 0 {
                    button {
                        class: "btn btn-subtle icon-btn", r#type: "button",
                        "aria-label": t!("model-model-drop-field-of-index", field = isolate(&dropped_label(&all, &held[i], i))), "data-testid": "index-drop-{i}",
                        onclick: move |_| { boxes.write().remove(i); },
                        {icons::icon("x", 16)}
                    }
                }
            }
        }
    }
}

/// The form of a new index (issue #281): one box to begin with, "Add field" for the next (eight at most), a field in one box only, the order
/// explained in a line, and Create when two fields are chosen. The SQL is behind "Advanced".
#[component]
fn NewIndexModal(info: CollectionInfo, open: Signal<bool>) -> Element {
    let st = use_context::<AppState>();
    let mut open = open;
    let mut boxes = use_signal(|| vec![String::new()]);
    let error = use_signal(String::new);
    let sql = use_signal(Vec::<String>::new);
    let all = choices(&info);
    let held = boxes();
    let message = (!picked(&held).is_empty())
        .then(|| index_fields::problem(&held))
        .flatten();
    let may_add = index_fields::can_add(&all, &held);
    let (preview_of, create_of) = (info.name.clone(), info.name.clone());
    let preview =
        move |_| preview_index(st, preview_of.clone(), picked(&boxes.peek()), (error, sql));
    let create = move |_| create_index(st, create_of.clone(), picked(&boxes.peek()), (open, error));
    rsx! {
        Modal { title: t!("model-model-add-index"), on_close: move |_| open.set(false), testid: "index-modal", side: true,
            if !error().is_empty() { ErrorAlert { text: error() } }
            p { class: "dimmed small", style: "margin:0", "data-testid": "index-order-line", {t!("model-model-index-order-line")} }
            IndexBoxes { all: all.clone(), boxes }
            if may_add {
                button {
                    class: "btn btn-light btn-sm", r#type: "button", "data-testid": "index-add-field", style: "align-self:flex-start",
                    onclick: move |_| boxes.write().push(String::new()),
                    {icons::icon("plus", 14)} {t!("model-model-add-field")}
                }
            }
            if held.len() >= index_fields::MOST_FIELDS {
                p { class: "dimmed small", style: "margin:0", {t!("model-model-index-most-fields", most = index_fields::MOST_FIELDS)} }
            }
            if let Some(text) = message { div { class: "error-text", role: "alert", "data-testid": "index-problem", "{text}" } }
            Disclosure { label: t!("common-advanced"), testid: "index-advanced",
                p { class: "dimmed small", style: "margin:0 0 0.5rem", {t!("model-model-advanced-sql-help")} }
                button { class: "btn btn-default btn-sm", r#type: "button", "data-testid": "index-preview", onclick: preview, {t!("common-preview-sql")} }
                if !sql().is_empty() { SqlPreview { sql: sql() } }
            }
            div { class: "modal-foot",
                button { class: "btn btn-default", r#type: "button", onclick: move |_| open.set(false), {t!("common-cancel")} }
                button { class: "btn btn-filled", r#type: "button", "data-testid": "index-create", disabled: index_fields::problem(&held).is_some(), onclick: create, {t!("model-model-add-index-2")} }
            }
        }
    }
}

/// The indexes on several fields of a collection.
#[component]
pub fn IndexesCard(info: CollectionInfo, rights: Rights) -> Element {
    let st = use_context::<AppState>();
    let columns = columns(rights.delete);
    let table = use_table(&format!("model.indexes.{}", info.name), &columns, 25);
    let mut open = use_signal(|| false);
    let mut ask = use_signal(|| None::<String>);
    let rows: Vec<Row> = info.indexes.iter().map(|i| row(&info, i, ask)).collect();
    let coll = info.name.clone();
    rsx! {
        DataTable {
            table, columns, rows,
            noun: t!("model-model-noun-index"), nouns: t!("model-model-nouns-indexes"),
            empty: t!("model-model-no-index-on-several-fields"),
            testid: "indexes-table", row_testid: "index-row",
            toolbar: rsx! {
                h3 { class: "card-title", style: "margin:0", {t!("model-model-indexes")} }
                if rights.create {
                    button {
                        class: "btn btn-filled btn-sm fields-add", r#type: "button", "data-testid": "new-index", "data-same-width": "add-button",
                        onclick: move |_| open.set(true), {icons::icon("plus", 16)} {t!("model-model-add-index-2")}
                    }
                }
            },
        }
        if open() { NewIndexModal { info: info.clone(), open } }
        if let Some(name) = ask() {
            Confirm {
                title: t!("model-model-delete-this-index"),
                text: t!("model-model-lists-that-used-it-get"),
                confirm_label: t!("model-model-delete-index"),
                on_confirm: move |_| {
                    let (coll, name) = (coll.clone(), name.clone());
                    ask.set(None);
                    dioxus::core::spawn_forever(async move {
                        match model_api::drop_index(st, &coll, &name).await {
                            Ok(()) => {
                                st.notify(t!("model-model-index-deleted"), false);
                                st.reload_schema().await;
                            }
                            Err(e) => st.notify(e, true),
                        }
                    });
                },
                on_close: move |_| ask.set(None),
            }
        }
    }
}

#[cfg(test)]
#[path = "indexes_tests.rs"]
mod tests;
