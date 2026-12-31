//! Textarea: a multi-line field that grows with its text (and shrinks again), up to a tallest
//! height after which it scrolls. Same box as the text input: border, radius, focus ring, and the
//! disabled, read-only and invalid states.

use crate::components::inputs::frame::use_field_id;
use crate::platform::dom::autosize;
use dioxus::prelude::*;

/// The classes of the field.
fn class_of(mono: bool, invalid: bool) -> &'static str {
    match (mono, invalid) {
        (true, true) => "textarea grows mono invalid",
        (true, false) => "textarea grows mono",
        (false, true) => "textarea grows invalid",
        (false, false) => "textarea grows",
    }
}

#[component]
pub fn Textarea(
    value: String,
    oninput: EventHandler<String>,
    #[props(default)] id: String,
    #[props(default)] testid: String,
    #[props(default)] aria_label: String,
    #[props(default)] placeholder: String,
    #[props(default)] mono: bool,
    #[props(default)] disabled: bool,
    #[props(default)] readonly: bool,
    #[props(default)] invalid: bool,
    /// How many lines tall the field is at least.
    #[props(default = 3)]
    rows: u32,
) -> Element {
    let id = use_field_id(id, "textarea");
    let (grow, grow_again) = (id.clone(), id.clone());
    // The height follows the text when the field is drawn and after every edit.
    use_effect(move || autosize(&grow));
    rsx! {
        textarea {
            id: "{id}",
            class: class_of(mono, invalid),
            placeholder: "{placeholder}",
            disabled,
            readonly,
            rows: "{rows}",
            "aria-label": if aria_label.is_empty() { None } else { Some(aria_label.clone()) },
            "aria-invalid": if invalid { "true" } else { "false" },
            "data-testid": "{testid}",
            value: "{value}",
            onmounted: move |_| autosize(&grow_again),
            oninput: {
                let id = id.clone();
                move |e| {
                    oninput.call(e.value());
                    autosize(&id);
                }
            },
        }
    }
}
