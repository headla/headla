//! "Use the API" on the API tokens page (the developers' page): a button in its header opens what the content API answers and four examples
//! to start from (list, filter, sign in, use a token), each with a title, a command in a box that wraps (no line is cut off) and a Copy button of its own (`components/data/code_example.rs`). It was a block of the Settings page; settings are for editors,
//! this is for the people who use the API.

use crate::components::icons;
use crate::components::{ApiExampleList, Modal};
use crate::i18n::t;
use dioxus::prelude::*;

/// The button "Use the API" in the header of the page, and the dialog it opens.
#[component]
pub fn ApiExamples() -> Element {
    let mut open = use_signal(|| false);
    rsx! {
        button { class: "btn btn-default head-inline", r#type: "button", "data-testid": "api-examples-open", onclick: move |_| open.set(true),
            {icons::icon("code", 16)} {t!("settings-settings-content-api")} }
        if open() {
            Modal { title: t!("settings-settings-content-api"), on_close: move |_| open.set(false), testid: "api-examples",
                ApiExampleList {}
            }
        }
    }
}
