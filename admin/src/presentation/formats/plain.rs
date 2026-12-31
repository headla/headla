//! The `plain` format (admin half): the value as it is: numbers in the number font, JSON in the code font, the rest as text; a text
//! longer than the cut of the field ends in "…" (issue #249), and the whole text is the tooltip.

use crate::i18n::t;
use crate::presentation::shared::{colour_of_field, exact_number, plain_cell, values};
use crate::presentation::{Cell, FormatView, Gallery};
use crate::util::options::read;
use dioxus::prelude::*;
use headla_core::items::search::{segments, uuid_segments};
use serde_json::Value;

/// The options of the `plain` format.
#[derive(Default)]
struct Options {
    /// Cut a text after this many characters (none: never).
    max_length: Option<u64>,
}

headla_wire::json_read!(Options { max_length });

headla_core::registry_entry! {
    /// The view of the `plain` format.
    Plain: "plain"
}

impl FormatView for Plain {
    fn cell(&self, c: &Cell) -> Element {
        let max = read::<Options>(&c.f.format_options).max_length;
        match c.v {
            Value::String(s) if max.is_some() && colour_of_field(c.f, c.v).is_none() => {
                let shown = values::cut(s, max);
                rsx! { span { "{shown}" } }
            }
            _ => plain_cell(c),
        }
    }

    fn exact(&self, c: &Cell) -> Element {
        match (c.f.kind.as_str(), c.v) {
            ("integer" | "float", Value::Number(_) | Value::String(_)) => {
                let t = exact_number(c);
                rsx! { span { class: "num", "{t}" } }
            }
            _ => plain_cell(c),
        }
    }

    /// A text that is searched, shown as it is, with the parts the search matched in `<mark>`: in a text every place a term occurs, in a UUID
    /// the whole value when a term is that UUID (the server matches a UUID only whole).
    fn marked(&self, c: &Cell, terms: &[String]) -> Option<Element> {
        let text = c.v.as_str().filter(|_| c.f.searchable)?;
        let parts = match c.f.kind.as_str() {
            "string" | "text" => segments(text, terms),
            "uuid" => uuid_segments(text, terms),
            _ => return None,
        };
        Some(rsx! {
            span {
                for (i, (part, hit)) in parts.into_iter().enumerate() {
                    if hit { mark { key: "{i}", "{part}" } } else { span { key: "{i}", "{part}" } }
                }
            }
        })
    }

    fn gallery(&self) -> Gallery {
        Gallery::format("plain", "string", serde_json::json!(t!("formats-plain-plain-text")))
    }
}
