//! The one line that says a person may only read a page (issue #546): an eye, a title and why, said to a screen reader with the page.

use super::Alert;
use dioxus::prelude::*;

/// The read-only notice of a page, above its content.
#[component]
pub fn ReadOnlyNotice(title: String, text: String) -> Element {
    rsx! {
        div { style: "margin-bottom:1rem",
            Alert { icon: "eye", title, role: "status".to_string(), testid: "page-read-only", "{text}" }
        }
    }
}
