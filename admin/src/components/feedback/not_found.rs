//! NotFound: the page for an address, an item or a collection that is not there. It says what is missing in plain words and has a
//! link back to the start of the admin, so nobody is left on a red error line with no way out (issue #262).

use crate::components::{icons, Link};
use crate::i18n::t;
use crate::router::Route;
use dioxus::prelude::*;

/// What is missing (`title`), why it may be missing (`text`) and the link back to the start.
#[component]
pub fn NotFound(
    title: String,
    text: String,
    /// The test id of the block (`not-found`; the page a person may not use is `no-access`, issue #544).
    #[props(default = "not-found".to_string())]
    testid: String,
    /// A chrome icon drawn in a round tile above the title, so the kind of screen shows at a glance (the no-access screen has a shield).
    #[props(default)]
    icon: String,
    /// A "Try again" button before the way back, for a screen that a failed read put up (the way back is then the second button).
    #[props(default)]
    retry: Option<EventHandler<()>>,
) -> Element {
    let back = if retry.is_some() {
        "btn btn-default"
    } else {
        "btn btn-filled"
    };
    rsx! {
        div { class: "empty not-found", "data-testid": "{testid}",
            if !icon.is_empty() {
                span { class: "not-found-icon", "aria-hidden": "true", {icons::icon(&icon, 28)} }
            }
            h2 { class: "not-found-title", "{title}" }
            p { class: "dimmed not-found-text", "{text}" }
            div { class: "not-found-actions",
                if let Some(retry) = retry {
                    button { class: "btn btn-filled", r#type: "button", "data-testid": "not-found-retry", onclick: move |_| retry.call(()),
                        {t!("components-not-found-try-again")} }
                }
                Link { to: Route::Home, class: "{back}", testid: "not-found-back",
                    {icons::icon("arrow-left", 16)} {t!("components-not-found-back-to-start")} }
            }
        }
    }
}
