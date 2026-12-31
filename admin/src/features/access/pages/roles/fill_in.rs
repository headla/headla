//! The "Fill in" block of the side panel (issue #1311), under the question about what may be saved: one row for each field the server
//! fills in when a save leaves it out. A row has the field's own control for a value (or the words of the variable), a choice of where
//! the value comes from (a value, the signed-in person, now) where the field takes more than a value, and a button that takes the row
//! out. Under a row: whether it fills the field when it is left empty or always, and the refusal of the server when it names the field.
//! Under the rows a picker adds a field. The rows are `preset::Preset`s.

use super::fill_link::LinkNote;
use super::fill_options;
use super::preset::{self, Fill, FillField, Mode, Preset};
use crate::app::state::{AppState, Schema};
use crate::components::{icons, Opt, Select};
use crate::i18n::{isolate, t};
use crate::presentation::controls::FieldControl;
use crate::presentation::shared::Offered;
use dioxus::prelude::*;

/// The rows with the one of `field` changed.
fn changed(rows: &[Preset], field: &str, fill: Fill) -> Vec<Preset> {
    let mut rows = rows.to_vec();
    if let Some(row) = rows.iter_mut().find(|r| r.field == field) {
        row.fill = fill;
    }
    rows
}

/// What a new row starts with: a switch is off, any other field has no value yet (Done waits for it).
fn start(f: &FillField) -> Fill {
    match f.info.kind.as_str() {
        "boolean" => Fill::Value(serde_json::json!(false)),
        _ => Fill::Empty,
    }
}

/// Where the value of a row comes from, for the choice beside it.
fn source_key(fill: &Fill) -> &'static str {
    match fill {
        Fill::Value(_) | Fill::Text(_) | Fill::Empty => "value",
        Fill::Person => "person",
        Fill::Now => "now",
    }
}

/// The sources the field takes: always a value, then the signed-in person and now where its type allows them.
fn sources(f: &FillField) -> Vec<Opt> {
    let mut all = vec![Opt::new("value", t!("access-fill-in-value"))];
    if f.person {
        all.push(Opt::new("person", t!("access-fill-in-person")));
    }
    if f.now {
        all.push(Opt::new("now", t!("access-fill-in-now")));
    }
    all
}

/// The button that takes the row of `field` out.
#[component]
fn RemoveRow(
    field: String,
    title: String,
    rows: Vec<Preset>,
    onchange: EventHandler<Vec<Preset>>,
) -> Element {
    let key = field.clone();
    rsx! {
        button {
            class: "btn btn-default icon-btn rule-remove", r#type: "button",
            "aria-label": t!("access-fill-in-remove", field = isolate(&title)), "data-testid": "panel-fill-remove-{key}",
            onclick: move |_| onchange.call(rows.iter().filter(|r| r.field != field).cloned().collect()),
            {icons::icon("trash", 16)}
        }
    }
}

/// The refusal of the server under the row of `field`; nothing when there is none.
#[component]
fn Refusal(field: String, text: String) -> Element {
    if text.is_empty() {
        return rsx! {};
    }
    rsx! { p { class: "rule-hint rule-misfit", role: "alert", "data-testid": "panel-fill-refused-{field}", "{text}" } }
}

#[component]
fn FillRow(
    field: FillField,
    rows: Vec<Preset>,
    writable: Option<Vec<String>>,
    refused: String,
    schema: Schema,
    onchange: EventHandler<Vec<Preset>>,
) -> Element {
    let st = use_context::<AppState>();
    let key = field.info.field.clone();
    // Each link row reads its own items (issue #1552), and again when more are asked for or a key is typed; a row that is no link reads none.
    let reach = use_signal(|| 1u64);
    let mut retry = use_signal(|| 0u32);
    // The key the row holds now, however it was chosen: each read looks it up when it lies beyond the items it lists. It is only peeked at,
    // so choosing an item does not read the list again.
    let now = rows
        .iter()
        .find(|r| r.field == key)
        .map(|r| r.fill.shown())
        .unwrap_or_default();
    let mut held = use_signal(|| now.clone());
    if *held.peek() != now {
        held.set(now.clone());
    }
    // Only a row that holds a value has a control that lists items; a row that holds the signed-in person or now reads none.
    let holds_value = rows
        .iter()
        .find(|r| r.field == key)
        .is_some_and(|r| matches!(r.fill, Fill::Value(_) | Fill::Text(_) | Fill::Empty));
    let mut wants = use_signal(|| holds_value);
    if *wants.peek() != holds_value {
        wants.set(holds_value);
    }
    let source = field.clone();
    let loaded = use_resource(move || {
        let (f, schema, times, _, wants) =
            (source.clone(), schema.clone(), reach(), retry(), wants());
        let key = held.peek().clone();
        async move {
            if !f.info.points_at_one() || !wants {
                return None;
            }
            Some(fill_options::load_one(st, f, schema, key, times).await)
        }
    });
    let got: Option<fill_options::Choices> = loaded().flatten();
    let choices = got
        .as_ref()
        .map(|c| fill_options::with_key(c.list.clone(), &now));
    let Some(row) = rows.iter().find(|r| r.field == key).cloned() else {
        return rsx! {};
    };
    let (for_value, for_source, for_remove) = (rows.clone(), rows.clone(), rows.clone());
    let (for_key, k_key, key_info) = (rows.clone(), key.clone(), field.info.clone());
    let listed = choices.as_ref().map_or(0, Vec::len);
    let (info, options) = (fill_options::control_for(&field, listed), sources(&field));
    let (k_value, k_source, k_pick) = (key.clone(), key.clone(), field.clone());
    let mode = match preset::mode_of(&key, &writable) {
        Mode::Always => t!("access-fill-in-always"),
        Mode::WhenEmpty => t!("access-fill-in-when-empty"),
    };
    let text = row.fill.shown_for(&field.info);
    rsx! {
        div { class: "fill-row", "data-testid": "panel-fill-row-{key}",
            if matches!(row.fill, Fill::Value(_) | Fill::Text(_) | Fill::Empty) {
                FieldControl {
                    f: info.clone(), value: text, options: choices.map(Offered::Known).unwrap_or_default(),
                    onchange: move |text: String| onchange.call(changed(&for_value, &k_value, preset::fill_of(&info, &text))),
                }
            } else {
                // The choice below says the variable, so the row has only the name of the field above it.
                span { class: "label", "data-testid": "panel-fill-name-{key}", "{field.info.title()}" }
            }
            if field.info.points_at_one() && holds_value {
                LinkNote {
                    field: key.clone(), title: field.info.title(), choices: got, limit: field.info.relation_limit(), reach, retry,
                    empty: matches!(row.fill, Fill::Empty),
                    onkey: move |k: String| {
                        if !k.is_empty() {
                            // As the row stores it (`007` is 7), so the item that is read is the one the row holds.
                            let fill = preset::fill_of(&key_info, &k);
                            held.set(fill.shown());
                            retry.set(retry() + 1);
                            onchange.call(changed(&for_key, &k_key, fill));
                        }
                    },
                }
            }
            div { class: "fill-foot",
                if options.len() > 1 {
                    Select {
                        value: source_key(&row.fill).to_string(), options, class: "sm", searchable: false,
                        aria_label: t!("access-fill-in-source", field = isolate(&field.info.title())), testid: "panel-fill-source-{key}",
                        onchange: move |k: String| {
                            let fill = match k.as_str() {
                                "person" => Fill::Person,
                                "now" => Fill::Now,
                                _ => start(&k_pick),
                            };
                            onchange.call(changed(&for_source, &k_source, fill));
                        },
                    }
                }
                span { class: "fill-mode dimmed", "data-testid": "panel-fill-mode-{key}", "{mode}" }
                RemoveRow { field: key.clone(), title: field.info.title(), rows: for_remove, onchange }
            }
            Refusal { field: key.clone(), text: refused }
        }
    }
}

/// A saved row of a field the block no longer lists: its key, what the server said about it, and the button that takes it out.
#[component]
fn StaleRow(
    field: String,
    rows: Vec<Preset>,
    refused: String,
    onchange: EventHandler<Vec<Preset>>,
) -> Element {
    let key = field.clone();
    rsx! {
        div { class: "fill-row", "data-testid": "panel-fill-row-{key}",
            span { class: "label", "data-testid": "panel-fill-name-{key}", "{field}" }
            div { class: "fill-foot",
                span { class: "fill-mode dimmed", {t!("access-fill-in-gone")} }
                RemoveRow { field: key.clone(), title: field.clone(), rows, onchange }
            }
            Refusal { field: key.clone(), text: refused }
        }
    }
}

/// The block: its title, the rows, what is missing, and the picker that adds a field. `refused` is the refusal of the server and
/// `refused_at` the field it names (none: the panel says it).
#[component]
pub fn FillIn(
    rows: Vec<Preset>,
    fields: Vec<FillField>,
    /// The fields the role may write (none: all of them).
    writable: Option<Vec<String>>,
    hint: String,
    refused: String,
    refused_at: Option<String>,
    schema: Schema,
    onchange: EventHandler<Vec<Preset>>,
) -> Element {
    let left: Vec<Opt> = fields
        .iter()
        .filter(|f| !rows.iter().any(|r| r.field == f.info.field))
        .map(|f| Opt::new(f.info.field.clone(), f.info.title()))
        .collect();
    let (for_add, all) = (rows.clone(), fields.clone());
    let waiting = !hint.is_empty() && preset::unfinished(&rows).is_some();
    rsx! {
        div { class: "panel-question panel-fill", "data-testid": "panel-fill",
            h3 { class: "panel-q-title", {t!("access-fill-in-title")} }
            // Not `panel-q-help`: the three questions have a line of help each, and the step counts those.
            p { class: "panel-fill-help dimmed", {t!("access-fill-in-help")} }
            // In the order the rows were added, which is the order the sentence of the panel names them.
            for f in rows.iter().filter_map(|r| fields.iter().find(|f| f.info.field == r.field)) {
                FillRow {
                    key: "{f.info.field}", field: f.clone(), rows: rows.clone(), writable: writable.clone(), onchange,
                    refused: if refused_at.as_deref() == Some(f.info.field.as_str()) { refused.clone() } else { String::new() },
                    schema: schema.clone(),
                }
            }
            for gone in preset::unlisted(&rows, &fields) {
                StaleRow {
                    key: "{gone}", field: gone.to_string(), rows: rows.clone(), onchange,
                    refused: if refused_at.as_deref() == Some(gone) { refused.clone() } else { String::new() },
                }
            }
            if waiting { p { class: "rule-hint", role: "status", "data-testid": "panel-fill-hint", "{hint}" } }
            if !left.is_empty() {
                Select {
                    value: String::new(), options: left, class: "sm", placeholder: t!("access-fill-in-add"),
                    aria_label: t!("access-fill-in-title"), testid: "panel-fill-add",
                    onchange: move |k: String| {
                        if let Some(f) = all.iter().find(|f| f.info.field == k) {
                            let mut more = for_add.clone();
                            more.push(Preset::new(&k, start(f)));
                            onchange.call(more);
                        }
                    },
                }
            }
        }
    }
}
