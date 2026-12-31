//! The `badge` format (admin half): a badge with a colour per value, always with its words and an icon (WCAG 2.2 SC 1.4.1).

use crate::components::StatusBadge;
use crate::presentation::shared::{colour_of_field, values, ColourSwatch, ValueBadge};
use crate::presentation::{Cell, FormatView, Gallery};
use crate::util::options::read;
use serde_json::Map;
use dioxus::prelude::*;
use serde_json::Value;

/// The options of the `badge` format.
#[derive(Default)]
struct Options {
    /// The colour of a badge, by value.
    colors: Map<String, Value>,
}

headla_wire::json_read!(Options { colors: default });

/// How a badge column shows one value: a choice of the field with its colour, or any word.
fn badge_cell(c: &Cell) -> Element {
    let (f, v) = (c.f, c.v);
    // A colour field shows its colour, not its code in a badge (issue #249).
    if let Some(code) = colour_of_field(f, v) {
        return rsx! { ColourSwatch { code } };
    }
    let colors = read::<Options>(&f.format_options).colors;
    let one = |word: &str| {
        let colour = values::colour_of(&colors, word);
        // A choice shows the text its field gives it, the same words as the dropdown (issue #438).
        let text = if f.choices.is_empty() {
            word.to_string()
        } else {
            f.value_text(word)
        };
        rsx! { ValueBadge { key: "{word}", text, colour, code: word.to_string() } }
    };
    match v {
        Value::Array(list) => rsx! {
            span { class: "badges",
                for w in list.iter().filter_map(Value::as_str) { {one(w)} }
            }
        },
        Value::String(s)
            if colors.is_empty() && !f.choices.is_empty() =>
        {
            // No colour chosen: the badge of the shared label map (its own colour and icon).
            rsx! { StatusBadge { code: s.clone(), text: Some(f.value_text(s)) } }
        }
        Value::String(s) => one(s),
        other => rsx! { span { "{other}" } },
    }
}

headla_core::registry_entry! {
    /// The view of the `badge` format.
    Badge: "badge"
}

impl FormatView for Badge {
    fn cell(&self, c: &Cell) -> Element {
        badge_cell(c)
    }

    fn gallery(&self) -> Gallery {
        Gallery::format("badge", "string", serde_json::json!("live")).choices(&["draft", "live"]).options(serde_json::json!({"colors": {"live": "green"}}))
    }
}
