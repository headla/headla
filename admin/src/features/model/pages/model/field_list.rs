//! The fields card: every field with its type and options.

use super::field_actions::FieldActions;
use super::field_editor::FieldDraft;
use super::field_kinds::kind_label;
use super::field_options::{details, options_text, phone_line, Options};
use super::field_order::{shown, use_field_sortable, Hands, Order};
use crate::app::state::{CollectionInfo, FieldInfo, Rights};
use crate::components::data_table::{sort_rows, use_table, Column, DataTable, Row, Table};
use crate::components::icons;
use crate::features::model::id_types;
use crate::i18n::t;
use dioxus::prelude::*;
use headla_core::SortKey;

/// The columns; on a phone the type and the options are the second line of the field (issue #341: the table fits the card). The buttons'
/// column only for a person who may change or delete fields (issue #546).
fn columns(actions: bool) -> Vec<Column> {
    let phone = crate::platform::media::window_width() <= 600;
    vec![
        // The name takes free room, so on a narrow card (the two-line layout) it is not squeezed into a few words beside a wide gap, and on
        // a phone the buttons end at the card's edge, under the Columns button (issues #342, #490).
        Column::new("field", &t!("common-field"))
            .sortable()
            .min(if phone { 140 } else { 180 })
            .grow(),
        Column::new("type", &t!("model-model-type"))
            .sortable()
            .min(190)
            .second_line(phone),
        // The options take the free room, so their chips are never cut; the note starts hidden (the Columns menu brings it back, issue #341).
        Column::new("options", &t!("model-model-options"))
            .sortable()
            .min(260)
            .grow()
            .second_line(phone),
        Column::new("help_text", &t!("common-note"))
            .sortable()
            .min(160)
            .grow()
            .hidden(),
    ]
    .into_iter()
    // Edit and the "…" menu on a phone; the moves, Edit and Delete on a wider window (issue #342).
    .chain(actions.then(|| Column::new("actions", "").min(if phone { 150 } else { 232 })))
    .collect()
}

fn row((f, id_type): (&FieldInfo, &str), order: &Order, hands: Hands) -> Row {
    let Hands {
        draft,
        error,
        confirm,
        pending,
        rights,
    } = hands;
    let (edit, name, primary) = (FieldDraft::editing(f), f.field.clone(), f.primary);
    let (type_label, note, options) = (kind_label(f), f.help_text.clone(), options_text(f));
    let (m2o, order_cell, title) = (f.kind == "m2o", order.clone(), f.title());
    let (cell_type, cell_note, shown) = (type_label.clone(), note.clone(), f.clone());
    let key_type = if primary {
        id_types::name(id_type)
    } else {
        String::new()
    };
    let phone_line = phone_line(primary, &type_label, &options, &key_type);
    Row {
        id: name.clone(),
        cells: vec![
            // The name people see; the key is in the quick look, not in the list (issue #341: no code names on the screen). On a phone the
            // type and the options are its second line.
            rsx! { div { class: "two-line", span { "{title}" }
            span { class: if primary { "phone-line dimmed small keep-line" } else { "phone-line dimmed small" }, "data-testid": "field-phone-line", "{phone_line}" } } },
            rsx! { span { class: if m2o { "badge violet" } else { "badge accent" }, "{cell_type}" } },
            rsx! { Options { f: shown, key_type: key_type.clone() } },
            rsx! { span { class: "dimmed", "{cell_note}" } },
            rsx! { if !primary { FieldActions { edit, name, title: title.clone(), order: order_cell, draft, error, confirm, pending, rights } } },
        ],
        // The tooltip and the name of the row are the field's label, not its key (issue #341).
        text: vec![
            f.title(),
            type_label.clone(),
            options.clone(),
            note,
            String::new(),
        ],
        title: f.title(),
        shown: vec![],
        details: details(f, type_label, options, key_type),
        open: None,
        changes: vec![],
    }
}

/// The rows of the fields, in the order the table is sorted by.
fn field_rows(fields: &[FieldInfo], info: &CollectionInfo, table: Table, hands: Hands) -> Vec<Row> {
    let mut sorted: Vec<&FieldInfo> = fields.iter().collect();
    sort_rows(
        &mut sorted,
        table.sort_param(),
        &["field", "type", "options", "help_text"],
        |f, column| match column {
            "field" => SortKey::text(&f.field),
            "type" => SortKey::text(&f.type_label()),
            "options" => SortKey::text(&options_text(f)),
            _ => SortKey::text(&f.help_text),
        },
    );
    let order = Order {
        collection: info.name.clone(),
        fields: fields.iter().map(|f| f.field.clone()).collect(),
    };
    sorted
        .into_iter()
        .map(|f| row((f, &info.id_type), &order, hands))
        .collect()
}

/// The key the column layout of the fields of `collection` is kept under. A phone keeps a layout of its own: the columns a desktop shows
/// (the type, the options) start hidden there, and a layout saved on a wider window must not bring them back beside the field's second
/// line, which already says them (issue #546 review).
fn layout_key(collection: &str) -> String {
    if crate::platform::media::window_width() <= 600 {
        format!("model.fields.phone.{collection}")
    } else {
        format!("model.fields.{collection}")
    }
}

#[component]
pub fn FieldsCard(
    info: CollectionInfo,
    draft: Signal<Option<FieldDraft>>,
    error: Signal<String>,
    confirm: Signal<Option<String>>,
    rights: Rights,
) -> Element {
    let (mut draft_w, mut error_w) = (draft, error);
    let pending = use_signal(|| None::<Vec<String>>);
    let hands = Hands {
        draft,
        error,
        confirm,
        pending,
        rights,
    };
    let columns = columns(rights.change || rights.delete);
    let table = use_table(&layout_key(&info.name), &columns, 25);
    let fields = shown(&info, pending.read().as_ref());
    // The order is changed by a person who may change the data model; the others see no handle (issue #546).
    let sortable = use_field_sortable(&fields, &info.name, table, pending);
    let rows = field_rows(&fields, &info, table, hands);
    rsx! {
        DataTable {
            table,
            columns,
            rows,
            sortable: rights.change.then_some(sortable),
            noun: t!("model-field-list-noun-field"),
            nouns: t!("model-model-nouns-fields"),
            empty: t!("model-model-no-fields-yet"),
            fold: true,
            testid: "fields-table",
            row_testid: "field-row",
            toolbar: rsx! {
                h3 { class: "card-title", style: "margin:0", {t!("common-fields")} }
                // The main action at the right, beside Columns, as on every other page (issue #342); only for a person who may add fields.
                if rights.create { button {
                    class: "btn btn-filled btn-sm fields-add",
                    "data-testid": "new-field", "data-same-width": "add-button",
                    onclick: move |_| {
                        error_w.set(String::new());
                        draft_w.set(Some(FieldDraft { kind: "string".into(), ..Default::default() }));
                    },
                    {icons::icon("plus", 16)} {t!("common-add-field")}
                } }
            },
        }
    }
}

#[cfg(test)]
#[path = "field_list_tests.rs"]
mod tests;
