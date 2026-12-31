//! Switch: an on/off setting that takes effect at once (WAI-ARIA Authoring Practices "Switch"):
//! `role="switch"` with `aria-checked`, Space (and Enter) change it, and the label is part of the
//! button so the whole line is the target. A line of help may stand under the label, as under a radio.

use crate::components::inputs::frame::use_field_id;
use dioxus::prelude::*;

#[component]
pub fn Switch(
    label: String,
    /// One line under the label, such as why the switch is off; empty: none.
    #[props(default)]
    description: String,
    checked: bool,
    onchange: EventHandler<bool>,
    #[props(default)] testid: String,
    #[props(default)] id: String,
    #[props(default)] disabled: bool,
    #[props(default)] readonly: bool,
) -> Element {
    let note = use_field_id(String::new(), "switch-note");
    rsx! {
        button {
            id: if id.is_empty() { None } else { Some(id.clone()) },
            class: if checked { "switch on" } else { "switch" },
            r#type: "button",
            role: "switch",
            disabled,
            "aria-checked": if checked { "true" } else { "false" },
            "aria-readonly": if readonly { "true" } else { "false" },
            "aria-describedby": if description.is_empty() { None } else { Some(note.clone()) },
            "data-testid": "{testid}",
            onclick: move |_| {
                if !readonly {
                    onchange.call(!checked);
                }
            },
            span { class: "switch-track", "aria-hidden": "true" }
            if description.is_empty() {
                span { class: "switch-label", "{label}" }
            } else {
                span { class: "switch-text",
                    span { class: "switch-label", "{label}" }
                    span { id: "{note}", class: "switch-desc", "{description}" }
                }
            }
        }
    }
}
