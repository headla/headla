//! The `link` format (admin half): a link, only to an address that cannot run script.

use crate::presentation::shared::{plain_cell, values};
use crate::presentation::{Cell, FormatView, Gallery};
use crate::util::options::read;
use dioxus::prelude::*;
use serde_json::Value;

/// The options of the `link` format.
#[derive(Default)]
struct Options {
    /// What is put before the value to make the address.
    prefix: String,
    new_tab: bool,
}

headla_wire::json_read!(Options {
    prefix: default,
    new_tab: default
});

/// A link when the value is an address that is safe to follow, else the value as text.
fn link_cell(c: &Cell, s: &str) -> Element {
    let Options { prefix, new_tab } = read(&c.f.format_options);
    match values::link_target(&prefix, s) {
        Some(href) if new_tab => {
            rsx! { a { class: "cell-link", href: "{href}", target: "_blank", rel: "noopener noreferrer", "{s}" } }
        }
        Some(href) => {
            rsx! { a { class: "cell-link", href: "{href}", rel: "noopener noreferrer", "{s}" } }
        }
        None => rsx! { span { "{s}" } },
    }
}

headla_core::registry_entry! {
    /// The view of the `link` format.
    Link: "link"
}

impl FormatView for Link {
    fn cell(&self, c: &Cell) -> Element {
        match c.v {
            Value::String(s) => link_cell(c, s),
            _ => plain_cell(c),
        }
    }

    fn gallery(&self) -> Gallery {
        Gallery::format("link", "string", serde_json::json!("https://example.com"))
    }
}
