//! The `yes-no` format (admin half): "Yes" and "No", or the words of the field, as a badge of words, a tick or a cross, or a switch
//! that is on or off (issue #249). The icon and the switch carry the words for a screen reader and as the tooltip, so the shape is
//! never the only sign.

use crate::components::icons::lucide::Lucide;
use crate::presentation::shared::{plain_cell, spoken, values};
use crate::presentation::{Cell, FormatView, Gallery};
use crate::util::options::read;
use dioxus::prelude::*;
use serde_json::Value;

/// How the yes or no is drawn: "words" (the default), "icon" or "switch".
fn display_of(options: &Value) -> &'static str {
    match read::<Options>(options).display.as_str() {
        "icon" => "icon",
        "switch" => "switch",
        _ => "words",
    }
}

/// The options of the `yes-no` format (the words are read with [`values::yes_no`]).
#[derive(Default)]
struct Options {
    /// `words` (the default), `icon` or `switch`.
    display: String,
}

headla_wire::json_read!(Options { display: default });

/// The cell of a yes or a no.
fn yes_no_cell(options: &Value, b: bool) -> Element {
    let words = values::yes_no(options, b);
    let icon = if b { "check" } else { "x" };
    match display_of(options) {
        "icon" => rsx! {
            span { class: if b { "bool-icon on" } else { "bool-icon" }, role: "img", "aria-label": "{words}", title: "{words}", "data-bool": "{b}",
                Lucide { name: icon.to_string(), size: 18 }
            }
        },
        "switch" => rsx! {
            span { class: if b { "bool-switch on" } else { "bool-switch" }, role: "img", "aria-label": "{words}", title: "{words}", "data-bool": "{b}",
                span { class: "bool-switch-thumb" }
            }
        },
        _ => rsx! { span { class: if b { "badge green" } else { "badge" }, "{words}" } },
    }
}

headla_core::registry_entry! {
    /// The view of the `yes-no` format.
    YesNo: "yes-no"
}

impl FormatView for YesNo {
    fn cell(&self, c: &Cell) -> Element {
        match c.v {
            Value::Bool(b) => yes_no_cell(&c.f.format_options, *b),
            _ => plain_cell(c),
        }
    }

    fn title(&self, c: &Cell) -> String {
        match c.v {
            Value::Bool(b) => values::yes_no(&c.f.format_options, *b),
            _ => spoken(c),
        }
    }

    fn gallery(&self) -> Gallery {
        Gallery::format("yes-no", "boolean", serde_json::json!(true))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_yes_or_a_no_is_drawn_as_the_field_says_and_as_words_otherwise() {
        assert_eq!(display_of(&json!({"display": "icon"})), "icon");
        assert_eq!(display_of(&json!({"display": "switch"})), "switch");
        assert_eq!(display_of(&json!({"display": "words"})), "words");
        assert_eq!(display_of(&json!({})), "words", "a field saved before the option");
        assert_eq!(display_of(&json!({"display": "<b>"})), "words");
    }
}
