//! CodeField: the field for a two-factor code. The code of an authenticator app is six digits, so
//! it is a PinInput (a whole code can be pasted, and the browser may fill it in). Where a recovery
//! code is also accepted, a button switches to a text field for it, as a recovery code is longer
//! and has letters. The value is the code in either form.

use super::PinInput;
use crate::components::TextField;
use crate::i18n::t;
use crate::util::unique_id;
use dioxus::prelude::*;

#[component]
pub fn CodeField(
    value: String,
    onchange: EventHandler<String>,
    #[props(default = t!("components-pin-input-code").to_string())] label: String,
    #[props(default)] description: String,
    /// Offer "Use a recovery code instead".
    #[props(default)]
    recovery: bool,
    #[props(default)] testid: String,
    #[props(default)] invalid: bool,
) -> Element {
    let mut by_recovery = use_signal(|| false);
    let label_id = use_hook(|| unique_id("code-label"));
    rsx! {
        div { class: "field code-field",
            div { id: "{label_id}", class: "label", "{label}" }
            if by_recovery() {
                TextField {
                    label: "",
                    value,
                    testid: "{testid}-recovery",
                    placeholder: t!("components-pin-input-recovery-code"),
                    error: if invalid { {t!("components-pin-input-check-code-and-try-again")}.to_string() } else { String::new() },
                    oninput: move |v: String| onchange.call(v),
                }
            } else {
                PinInput { value, onchange, testid: "{testid}", aria_label: "{label}", invalid }
            }
            if !description.is_empty() { div { class: "description", "{description}" } }
            if recovery {
                button {
                    class: "auth-link code-switch",
                    r#type: "button",
                    "data-testid": "{testid}-switch",
                    // Only this link is exempt: its 44 px touch box starts above its words, which stand near the boxes.
                    "data-layout-ok": "overlap: the touch box of the recovery-code link starts above its words",
                    onclick: move |_| {
                        by_recovery.set(!by_recovery());
                        onchange.call(String::new());
                    },
                    if by_recovery() { {t!("components-pin-input-use-code-from-app")} } else { {t!("components-pin-input-use-recovery-code-instead")} }
                }
            }
        }
    }
}
