//! The formats of the admin: how the value of a field is shown in collection tables and in relation
//! pickers (issue #1). One module per format in this folder, each with `pub static ENTRY` of a type that
//! implements `FormatView`; the list is generated from the folder (`build.rs`), so a new format is a new
//! module. The format is a setting of the field (`FieldInfo::format` with its options); [`cell`] and
//! [`title`] ask the entry with that id. "Formatter" is the developer word for this code. A format only
//! changes what is shown: the stored value, the API and the item form do not change. The pure parts
//! (words for a number, a safe link, a distance in time) are in `shared/` and unit-tested.

use crate::app::state::{FieldInfo, Schema};
use crate::i18n::dates;
use crate::presentation::shared::cells::{date_cell, words_are_exact};
use crate::presentation::shared::{colour_of_field, ColourSwatch};
use crate::presentation::{Cell, FormatView};
use dioxus::prelude::*;
use headla_core::Registry;
use serde_json::Value;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/formats.rs"));

/// The formats of the admin, as a registry of their own.
pub fn builtin() -> Registry<dyn FormatView> {
    Registry::new(entries())
}

/// The formats of the admin as one shared value.
pub fn shared() -> &'static Registry<dyn FormatView> {
    static SHARED: OnceLock<Registry<dyn FormatView>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

/// The view of a format; plain for an id that is not known.
pub fn view(id: &str) -> &'static dyn FormatView {
    shared().get(id).unwrap_or(&plain::ENTRY)
}

/// The full text of a cell, shown as a tooltip when the cell is cut short.
pub fn title(schema: &Schema, f: &FieldInfo, v: &Value) -> String {
    if v.is_null() {
        return String::new();
    }
    let env = crate::i18n::env();
    view(&f.format).title(&Cell {
        schema,
        f,
        v,
        env: &env,
    })
}

/// A value as a table cell with what a search matched marked, when the format of the field marks (the plain one does for text); None otherwise.
pub fn marked(schema: &Schema, f: &FieldInfo, v: &Value, terms: &[String]) -> Option<Element> {
    if v.is_null() || terms.is_empty() {
        return None;
    }
    let env = crate::i18n::env();
    view(&f.format).marked(
        &Cell {
            schema,
            f,
            v,
            env: &env,
        },
        terms,
    )
}

/// How a value looks in a table cell, by the format of the field.
pub fn cell(schema: &Schema, f: &FieldInfo, v: &Value) -> Element {
    drawn(schema, f, v, |c| view(&f.format).cell(c))
}

/// A value with nothing left out, for a person who is about to make it live (issue #1936): a moment has its day, its clock and its zone in every
/// format, a colour its code, a list whose words do not say where each ends is JSON, and the format writes the rest whole.
pub fn exact(schema: &Schema, f: &FieldInfo, v: &Value) -> Element {
    drawn(schema, f, v, |c| match colour_of_field(f, v) {
        Some(code) => rsx! { ColourSwatch { code, show_code: true } },
        None if f.kind == "dateTime" => date_cell(c, |s| dates::whole(s, c.env)),
        None if f.kind == "json" && !words_are_exact(v) => {
            rsx! { span { class: "mono", "{v}" } }
        }
        None => view(&f.format).exact(c),
    })
}

/// What `draw` makes of a value; a dash for nothing.
fn drawn(schema: &Schema, f: &FieldInfo, v: &Value, draw: impl Fn(&Cell) -> Element) -> Element {
    if v.is_null() {
        return rsx! { span { class: "dimmed", "—" } };
    }
    let env = crate::i18n::env();
    let c = Cell {
        schema,
        f,
        v,
        env: &env,
    };
    draw(&c)
}
