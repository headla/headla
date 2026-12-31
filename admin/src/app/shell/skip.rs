//! The skip link: the first thing a keyboard reaches on every page, drawn only while it has the
//! focus, which moves the focus to the main content and so past the header and the whole
//! navigation (WCAG 2.2 SC 2.4.1 Bypass Blocks, level A; technique G1).

use crate::i18n::t;
use crate::platform::focus::focus;
use dioxus::prelude::*;

/// The id of the main content (`<main id="content">`). Not `main`: the page's root element has that id.
pub const MAIN_ID: &str = "content";

/// Put the focus on the main content.
fn focus_main() {
    focus(MAIN_ID);
}

#[component]
pub fn SkipLink() -> Element {
    rsx! {
        a {
            class: "skip-link",
            href: "#{MAIN_ID}",
            "data-testid": "skip-link",
            onclick: move |e| {
                // The address bar is the admin's router: a fragment must not change it.
                e.prevent_default();
                focus_main();
            },
            {t!("shell-skip-skip-to-content")}
        }
    }
}
