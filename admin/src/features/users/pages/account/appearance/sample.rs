//! A small sample of the admin drawn with the theme being edited: text, a link, buttons, badges, a field and a table row, so a
//! person sees what the colours do next to the colour boxes (the whole page follows the theme while it is edited too).

use crate::i18n::t;
use dioxus::prelude::*;

#[component]
pub fn ThemeSample() -> Element {
    rsx! {
        div { class: "theme-sample", "data-testid": "theme-sample", role: "group", "aria-label": t!("users-account-sample-of-theme"),
            p { style: "margin:0", {t!("users-account-body-text-with")} a { href: "#", style: "text-decoration:underline", onclick: move |e| e.prevent_default(), {t!("users-account-link")} } "." }
            p { class: "dimmed small", style: "margin:0", {t!("users-account-secondary-text-under-it")} }
            div { class: "row",
                button { class: "btn btn-filled", r#type: "button", {t!("users-account-primary")} }
                button { class: "btn btn-default", r#type: "button", {t!("common-default")} }
                button { class: "btn btn-danger", r#type: "button", {t!("common-delete")} }
            }
            div { class: "row",
                span { class: "badge green", {t!("users-account-success")} }
                span { class: "badge orange", {t!("users-account-warning")} }
                span { class: "badge red", {t!("users-account-danger")} }
            }
            input { class: "input", r#type: "text", value: "A field", "aria-label": t!("users-account-sample-field"), readonly: true }
        }
    }
}
