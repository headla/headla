//! Your language (issue #21): the language the admin is written in, from the choices of the admin or "the language of my browser". The
//! choice is shown at once and saved with the account, so it follows the person to every browser.

use crate::app::state::AppState;
use crate::components::SelectField;
use crate::i18n::{languages, t};
use dioxus::prelude::*;

/// The value of the choice "the language of my browser".
const BROWSER: &str = "browser";

/// The choices: the browser's language, then each language by its own name.
fn options() -> Vec<(String, String)> {
    let mut all = vec![(BROWSER.to_string(), t!("users-account-language-browser"))];
    all.extend(languages::all().into_iter().map(|l| (l.tag, l.name)));
    all
}

#[component]
pub fn LanguageCard() -> Element {
    let st = use_context::<AppState>();
    let chosen = st
        .me
        .read()
        .as_ref()
        .and_then(|m| m.preferences.language.clone())
        .unwrap_or_else(|| BROWSER.to_string());
    rsx! {
        div { class: "card", "data-testid": "language-card",
            h3 { class: "card-title", {t!("users-account-language-title")} }
            p { class: "dimmed", style: "margin-top:0", {t!("users-account-language-about")} }
            div { class: "field-narrow",
                SelectField {
                    label: t!("users-account-language-label"), value: chosen, options: options(), testid: "account-language",
                    onchange: move |v: String| st.choose_language((v != BROWSER).then_some(v)),
                }
            }
        }
    }
}
