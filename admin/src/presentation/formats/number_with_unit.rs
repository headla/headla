//! The `number-with-unit` format (admin half): "12.5 kg", "€40".

use crate::presentation::shared::{exact_number_cell, number_cell, plain_cell, spoken};
use crate::presentation::{Cell, FormatView, Gallery};
use dioxus::prelude::*;
use serde_json::Value;

headla_core::registry_entry! {
    /// The view of the `number-with-unit` format.
    NumberWithUnit: "number-with-unit"
}

impl FormatView for NumberWithUnit {
    fn cell(&self, c: &Cell) -> Element {
        match c.v {
            Value::Number(_) | Value::String(_) => {
                let t = number_cell(c);
                rsx! { span { class: "num", "{t}" } }
            }
            _ => plain_cell(c),
        }
    }

    fn exact(&self, c: &Cell) -> Element {
        match c.v {
            Value::Number(_) | Value::String(_) => {
                let t = exact_number_cell(c);
                rsx! { span { class: "num", "{t}" } }
            }
            _ => plain_cell(c),
        }
    }

    fn title(&self, c: &Cell) -> String {
        match c.v {
            Value::Number(_) | Value::String(_) => number_cell(c),
            _ => spoken(c),
        }
    }

    fn gallery(&self) -> Gallery {
        Gallery::format("number-with-unit", "float", serde_json::json!(12.5)).options(serde_json::json!({"unit": "kg"}))
    }
}
