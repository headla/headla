//! Gallery: the feedback components (issue #407): alerts in their colours and one that closes (and comes back with a button), and
//! messages (the cards of the corner) stacked as they appear there, plus a button that raises a real message, to see it come, close
//! with its button, and go.

use super::{Demo, Section};
use crate::app::state::AppState;
use crate::components::{Alert, ErrorAlert, Notification};
use dioxus::prelude::*;

#[component]
fn AlertDemos() -> Element {
    // The closable alert goes when its close button is pressed; a button brings it back.
    let mut open = use_signal(|| true);
    rsx! {
        Demo { title: "Information",
            Alert { title: "Heads up", testid: "g-alert-info", "The import runs in the background; you can leave this page." }
        }
        Demo { title: "Error",
            div { "data-testid": "g-alert-error-box",
                ErrorAlert { text: "The server could not be reached." }
            }
        }
        Demo { title: "Warning",
            Alert { color: "orange", icon: "triangle-exclamation-point", title: "Check the address", testid: "g-alert-warning", "The address differs from the one the provider knows." }
        }
        Demo { title: "With a close button",
            if open() {
                Alert { color: "red", icon: "circle-exclamation-point", title: "Could not save", testid: "g-alert-closable", on_close: move |_| open.set(false),
                    "The server could not be reached." }
            } else {
                div {
                    button { class: "btn btn-default", r#type: "button", "data-testid": "g-alert-reopen", onclick: move |_| open.set(true), "Show the alert again" }
                }
            }
        }
    }
}

#[component]
fn NoteDemos() -> Element {
    let st = use_context::<AppState>();
    rsx! {
        Demo { title: "With a title, an error, and words only",
            div { class: "demo-stack",
                Notification { title: "Saved", text: "The article was saved.", testid: "g-note", on_close: |_| {} }
                Notification { title: "Could not save", text: "The server could not be reached.", error: true, testid: "g-note-error", on_close: |_| {} }
                Notification { text: "Copied", testid: "g-note-plain" }
            }
        }
        Demo { title: "A real message in the corner",
            div {
                button { class: "btn btn-default", r#type: "button", "data-testid": "g-notify", onclick: move |_| st.notify("A message from the gallery", false), "Show a message" }
            }
        }
    }
}

#[component]
pub fn FeedbackSections() -> Element {
    rsx! {
        Section { id: "alerts", title: "Alert", note: "A coloured box with an icon, a bold title and the message.", AlertDemos {} }
        Section { id: "notifications", title: "Notification", note: "Messages that appear in the corner: a coloured bar, an optional title and a close button.", NoteDemos {} }
    }
}
