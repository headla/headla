//! Examples of the content API (issue #106): each one has a title, its command in a box (wrapped, so no line is cut off) and a Copy button of
//! its own. The commands are for the address the admin is served from; on this machine's own address they use a placeholder for the address of
//! the project, so nobody copies "127.0.0.1" into a script.

use crate::components::icons;
use crate::i18n::t;
use crate::platform::{clipboard, location};
use dioxus::prelude::*;

/// The address the examples use: the one the admin is served from, unless that is this machine's own.
fn shown_origin(origin: &str) -> String {
    let local = ["127.0.0.1", "localhost", "[::1]"]
        .iter()
        .any(|h| origin.contains(h));
    if local || origin.is_empty() {
        t!("components-code-example-your-address")
    } else {
        origin.to_string()
    }
}

/// The four examples (list, filter, sign in, use a token): (title, command).
fn api_examples() -> Vec<(String, String)> {
    let origin = shown_origin(&location::origin());
    vec![
        (
            t!("auth-tokens-example-caption-list"),
            t!("auth-tokens-example-list", origin = origin.clone()),
        ),
        (
            t!("auth-tokens-example-caption-filter"),
            t!("auth-tokens-example-filter", origin = origin.clone()),
        ),
        (
            t!("auth-tokens-example-caption-login"),
            t!("auth-tokens-example-login", origin = origin.clone()),
        ),
        (
            t!("auth-tokens-example-caption-token"),
            t!("auth-tokens-example-token", origin = origin),
        ),
    ]
}

/// One example: its title, its command and its Copy button.
#[component]
fn CodeExample(caption: String, command: String) -> Element {
    let mut copied = use_signal(|| false);
    let to_copy = command.clone();
    rsx! {
        div { class: "api-example", "data-testid": "api-example",
            div { class: "row", style: "justify-content:space-between;align-items:center",
                h3 { class: "api-example-caption", "{caption}" }
                button { class: "btn btn-default btn-sm", r#type: "button", "data-testid": "api-examples-copy",
                    onclick: move |_| {
                        let text = to_copy.clone();
                        spawn(async move { copied.set(clipboard::copy_text(&text).await); });
                    },
                    {icons::icon("copy", 14)}
                    if copied() { {t!("components-copy-button-copied")} } else { {t!("components-copy-button-copy")} }
                }
            }
            div { class: "code-block wrap", tabindex: "0", "data-layout-ok": "text: the command wraps, nothing is cut off", "{command}" }
        }
    }
}

/// All the examples, one under the other.
#[component]
pub fn ApiExampleList() -> Element {
    rsx! {
        div { class: "api-examples",
            p { class: "dimmed", style: "margin:0", {t!("settings-settings-read-and-write-content-from")} }
            for (caption, command) in api_examples() {
                CodeExample { key: "{caption}", caption, command }
            }
        }
    }
}
