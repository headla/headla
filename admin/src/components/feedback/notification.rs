//! Notification: one message card in the common look (issue #407): no frame, a shadow, a 6 px bar at the start in the colour of the
//! message (red for an error), an optional bold title over dimmed words, and a close button at the end.
//!
//! The close button is in the tab order and has a name, so the keyboard can take a message away before its time. In the corner the
//! card is outside the live regions (`notifications.rs` says its words there), so the name of the button is never read as part of
//! the message; `announced` then hides the card's own words from screen readers, which would otherwise meet them twice.

use crate::components::icons;
use crate::i18n::t;
use dioxus::prelude::*;

#[component]
pub fn Notification(
    text: String,
    #[props(default)] title: Option<String>,
    #[props(default)] error: bool,
    #[props(default)] testid: String,
    #[props(default)] on_close: Option<EventHandler<()>>,
    /// A live region says the words already: the card keeps them from screen readers (its close button stays reachable).
    #[props(default)]
    announced: bool,
) -> Element {
    rsx! {
        div { class: if error { "notification error" } else { "notification" }, "data-testid": "{testid}",
            div { class: "notification-body", "aria-hidden": if announced { "true" },
                if let Some(title) = title {
                    div { class: "notification-title", "{title}" }
                }
                div { class: "notification-text", "{text}" }
            }
            if let Some(close) = on_close {
                button {
                    class: "notification-close icon-tip",
                    r#type: "button",
                    "aria-label": t!("common-close"),
                    onclick: move |_| close.call(()),
                    {icons::icon("x", 16)}
                }
            }
        }
    }
}
