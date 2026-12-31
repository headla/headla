//! PasswordInput: a password field with a button that shows or hides what is typed (the button
//! says which, and `aria-pressed` tells whether the password is shown) and an optional hint about
//! the password policy that the field points to with `aria-describedby`. The hint stands under the
//! box, like the help text of every field (issue #1074); a message about the value follows it. Paste is never blocked.

use crate::components::icons;
use crate::components::inputs::frame::field_props;
use crate::i18n::t;
use crate::util::{box_class, unique_id};
use dioxus::prelude::*;

field_props! {
    /// What a PasswordInput is given.
    pub struct PasswordProps {
        pub value: String,
        pub onchange: EventHandler<String>,
        #[props(default)]
        pub placeholder: String,
        /// `current-password` (the default) or `new-password`.
        #[props(default = "current-password".to_string())]
        pub autocomplete: String,
        /// What the policy asks, shown above the box ("At least 15 characters").
        #[props(default)]
        pub hint: String,
        /// The id of the message under the box that says what is wrong, or of the text that says why it is disabled: the field points to it.
        #[props(default)]
        pub error_id: String,
    }
}

#[component]
pub fn PasswordInput(props: PasswordProps) -> Element {
    let given = props.id.clone();
    let id = use_hook(move || {
        if given.is_empty() {
            unique_id("password")
        } else {
            given
        }
    });
    let mut shown = use_signal(|| false);
    let hint_id = format!("{id}-hint");
    let toggle = if shown() {
        t!("components-password-input-hide-password")
    } else {
        t!("components-password-input-show-password")
    };
    let class = box_class("field-box", props.invalid, props.disabled, props.readonly);
    let onchange = props.onchange;
    rsx! {
        div { class,
            input {
                id: "{id}", class: if props.value.is_empty() { "field-input" } else { "field-input filled" }, r#type: if shown() { "text" } else { "password" },
                autocomplete: "{props.autocomplete}", placeholder: "{props.placeholder}",
                disabled: props.disabled, readonly: props.readonly,
                "aria-label": if props.aria_label.is_empty() { None } else { Some(props.aria_label.clone()) },
                "aria-describedby": match (props.hint.is_empty(), props.error_id.is_empty()) {
                    (true, true) => None,
                    (false, true) => Some(hint_id.clone()),
                    (true, false) => Some(props.error_id.clone()),
                    (false, false) => Some(format!("{hint_id} {}", props.error_id)),
                },
                "aria-invalid": if props.invalid { "true" } else { "false" },
                "data-testid": "{props.testid}", value: "{props.value}",
                oninput: move |e| onchange.call(e.value()),
            }
            // A box that cannot be typed in has nothing to show or hide (issue #1193).
            if !props.disabled {
                button { class: "field-btn icon-tip", r#type: "button", "aria-label": "{toggle}",
                    "aria-pressed": if shown() { "true" } else { "false" }, "data-testid": "{props.testid}-toggle",
                    onclick: move |_| shown.set(!shown()),
                    if shown() { {icons::icon("eye-off", 16)} } else { {icons::icon("eye", 16)} }
                }
            }
        }
        if !props.hint.is_empty() {
            div { id: "{hint_id}", class: "description", "{props.hint}" }
        }
    }
}
