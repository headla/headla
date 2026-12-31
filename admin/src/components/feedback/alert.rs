//! Alerts: a coloured box with a 20 px icon, a bold title in the box's colour and the message under it (the common alert look,
//! issue #407). `Alert` takes the colour (`blue`, `red`, `orange` or `accent`), the icon, the title, the message and, when it can be
//! closed, what closing does (a × at the end of the title's line). `ErrorAlert` is the red one that says something went wrong, and
//! `WarningAlert` the orange one with the triangle before its title (issue #433).

use crate::components::icons;
use crate::i18n::t;
use dioxus::prelude::*;

#[component]
pub fn Alert(
    /// The colour class: `blue` (the default), `red`, `orange` or `accent`.
    #[props(default = "blue".to_string())]
    color: String,
    /// The Lucide icon at the start.
    #[props(default = "info".to_string())]
    icon: String,
    title: String,
    /// The ARIA role, `status` for a warning that appears with the page; none by default.
    #[props(default)]
    role: Option<String>,
    #[props(default)] testid: String,
    /// What the close button does; no close button when None.
    #[props(default)]
    on_close: Option<EventHandler<()>>,
    children: Element,
) -> Element {
    let class = ["alert", color.as_str()].join(" ");
    rsx! {
        div { class, role, "data-testid": "{testid}",
            span { class: "alert-icon", "aria-hidden": "true", {icons::icon(&icon, 20)} }
            div { class: "alert-body",
                div { class: "alert-title", "{title}" }
                div { class: "alert-message", {children} }
            }
            if let Some(close) = on_close {
                button {
                    class: "alert-close icon-tip",
                    r#type: "button",
                    "aria-label": t!("common-close"),
                    "data-testid": "{testid}-close",
                    onclick: move |_| close.call(()),
                    {icons::icon("x", 16)}
                }
            }
        }
    }
}

#[component]
pub fn ErrorAlert(
    text: String,
    /// What went wrong in a few words; empty: "Something went wrong".
    #[props(default)]
    title: String,
) -> Element {
    let title = if title.is_empty() {
        t!("components-alert-something-went-wrong")
    } else {
        title
    };
    rsx! {
        Alert {
            color: "red",
            icon: "circle-exclamation-point",
            title,
            testid: "error-alert",
            "{text}"
        }
    }
}

/// A warning: the triangle icon, then the title above its text (`children`).
#[component]
pub fn WarningAlert(title: String, testid: String, children: Element) -> Element {
    rsx! {
        Alert { color: "orange", icon: "triangle-exclamation-point", title, role: "status".to_string(), testid, {children} }
    }
}
