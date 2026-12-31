//! The email input, and the password input with a show / hide toggle.

use crate::components::PasswordInput as SharedPassword;
use crate::i18n::t;
use dioxus::prelude::*;

#[component]
pub fn PasswordInput(value: Signal<String>, invalid: bool) -> Element {
    let mut value = value;
    rsx! {
        div { class: "field",
            label { class: "label", r#for: "login-password", {t!("auth-login-password-label")} }
            SharedPassword {
                id: "login-password",
                value: value(),
                testid: "login-password",
                placeholder: t!("auth-login-password-placeholder"),
                invalid,
                onchange: move |v: String| value.set(v),
            }
        }
    }
}

#[component]
pub fn EmailInput(value: Signal<String>, invalid: bool) -> Element {
    let mut value = value;
    rsx! {
        div { class: "field",
            label { class: "label", r#for: "login-email", {t!("auth-login-email-label")} }
            input {
                id: "login-email",
                class: if invalid { "input invalid" } else { "input" },
                r#type: "email",
                autocomplete: "username",
                placeholder: t!("auth-login-email-placeholder"),
                value: "{value}",
                "data-testid": "login-email",
                oninput: move |e| value.set(e.value()),
            }
        }
    }
}
