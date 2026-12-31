//! One area of the item form, the writing column or the details rail, drawn as its sections (issue #284): a heading, a group that folds
//! under it when the field says so, and the fields in rows by the width each takes. A field with an error keeps its folded group open.

use super::field_input::FieldInput;
use super::follow;
use super::sections::{sections, Section};
use super::Editing;
use crate::app::state::{CollectionInfo, FieldInfo};
use crate::components::Disclosure;
use crate::presentation::shared::Offered;
use dioxus::prelude::*;
use std::collections::HashMap;

/// The fields of one area. The rail is one column, so its fields never share a row and need no room for a help text.
#[component]
pub fn ItemArea(
    fields: Vec<FieldInfo>,
    rail: bool,
    info: CollectionInfo,
    ed: Editing,
    options: HashMap<String, Offered>,
    changed: Vec<String>,
    new: bool,
    read_only: bool,
) -> Element {
    let list = sections(fields);
    rsx! {
        for (n, s) in list.into_iter().enumerate() {
            // Keyed by the field that starts the section, so a section added or removed above keeps the state of the others.
            SectionBlock { key: "{s.fields[0].field}", n, s, rail, info: info.clone(), ed, options: options.clone(), changed: changed.clone(), new, read_only }
        }
    }
}

/// One section: its heading (a button that folds it, or plain) and its fields.
#[component]
fn SectionBlock(
    n: usize,
    s: Section,
    rail: bool,
    info: CollectionInfo,
    ed: Editing,
    options: HashMap<String, Offered>,
    changed: Vec<String>,
    new: bool,
    read_only: bool,
) -> Element {
    let wrong = s
        .fields
        .iter()
        .any(|f| ed.problems.read().contains_key(&f.field));
    let class = if rail {
        "item-fields item-rail"
    } else {
        "grid-2 item-fields"
    };
    let fields = rsx! {
        div { class: "{class}",
            for f in s.fields.iter() {
                ItemField { key: "{f.field}", f: f.clone(), ed, options: options.get(&f.field).cloned().unwrap_or_default(), changed: changed.contains(&f.field), followers: follow::followers(&info.fields, &f.field), new, read_only }
            }
        }
    };
    let testid = format!("form-section-{n}");
    rsx! {
        div { class: "form-section", "data-testid": "{testid}",
            match (s.title.clone(), s.collapsible) {
                (Some(title), true) => rsx! {
                    Disclosure { label: title, testid: "{testid}-fold", open: true, keep_open: wrong, {fields} }
                },
                (Some(title), false) => rsx! {
                    h3 { class: "form-section-title", "data-testid": "{testid}-title", "{title}" }
                    {fields}
                },
                (None, _) => rsx! { {fields} },
            }
        }
    }
}

/// One field of either area, with what the form knows about it.
#[component]
fn ItemField(
    f: FieldInfo,
    ed: Editing,
    options: Offered,
    changed: bool,
    followers: Vec<String>,
    new: bool,
    read_only: bool,
) -> Element {
    rsx! {
        FieldInput { f: f.clone(), options, form: ed.form, problems: ed.problems, changed, followers, locked: read_only || !f.rights.editable(new) }
    }
}
