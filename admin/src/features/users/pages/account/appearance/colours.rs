//! One colour of the theme editor: its name, the shared colour input (the colour as hex text, with its preview) and the marks of the
//! pairs it fails. A colour that is not whole yet leaves the theme as it was and marks the field invalid.

use super::rows::Row;
use crate::components::ColorInput;
use dioxus::prelude::*;

#[component]
pub fn ColourRow(row: Row, onchange: EventHandler<(String, String)>) -> Element {
    let (name, id) = (row.name, format!("colour-{}", row.name));
    rsx! {
        div { class: "colour-row", "data-testid": "colour-{name}",
            label { class: "label", r#for: "{id}-field", "{row.label}" }
            ColorInput { id: "{id}-field", testid: "colour-{name}", aria_label: "{row.label}", value: row.value.clone(),
                invalid: !row.problems.is_empty(), swatches: false,
                onchange: move |hex: String| {
                    if !hex.is_empty() {
                        onchange.call((name.to_string(), hex));
                    }
                } }
            div { class: "colour-marks", "data-testid": "colour-{name}-marks",
                for problem in row.problems.iter() { div { key: "{problem}", class: "description invalid-text", "{problem}" } }
            }
        }
    }
}
