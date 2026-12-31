//! The `related-items` format (admin half): the titles of the related items of a one-to-many or many-to-many, the first
//! few and how many more.

use crate::i18n::t;
use crate::presentation::shared::many::{summary, titles};
use crate::presentation::shared::plain_cell;
use crate::util::options::read;
use crate::presentation::{Cell, FormatView, Gallery};
use dioxus::prelude::*;
use serde_json::Value;

/// The options of the `related-items` format.
#[derive(Default)]
struct Options {
    /// How many titles are written before "and more" (3 when not set).
    shown: Option<u64>,
}

headla_wire::json_read!(Options { shown });

headla_core::registry_entry! {
    /// The view of the `related-items` format.
    RelatedItems: "related-items"
}

impl FormatView for RelatedItems {
    fn cell(&self, c: &Cell) -> Element {
        match c.v {
            Value::Array(list) if !list.is_empty() => {
                let shown = read::<Options>(&c.f.format_options).shown.map_or(3, |n| n as usize);
                let found = titles(c);
                // Without the titles (the related collection is not loaded) the count is still true.
                let text = match found.is_empty() {
                    true => t!("formats-related-items", count = list.len()),
                    false => summary(&found, shown),
                };
                rsx! { span { "{text}" } }
            }
            Value::Array(_) => rsx! { span { class: "dimmed", {t!("common-none")} } },
            _ => plain_cell(c),
        }
    }

    fn gallery(&self) -> Gallery {
        Gallery::format(
            "related-items",
            "m2m",
            serde_json::json!([{"id": 1}, {"id": 2}]),
        )
    }
}
