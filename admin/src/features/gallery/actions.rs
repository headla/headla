//! Gallery: the action components (issue #407): buttons in every variant, disabled, small, with an icon, danger and loading; icon
//! buttons in their variants and sizes; badges in their variants, colours and sizes; the copy button (copied, icon only with its
//! tooltip, disabled); and key caps.

use super::{Demo, Section};
use crate::components::{icons, CopyButton, Kbd};
use crate::i18n::t;
use dioxus::prelude::*;

/// The variants every button and icon button comes in.
const VARIANTS: [&str; 5] = ["filled", "light", "outline", "subtle", "default"];

#[component]
fn ButtonDemos() -> Element {
    rsx! {
        Demo { title: "Variants",
            div { class: "row wide",
                for v in VARIANTS {
                    button { key: "{v}", class: "btn btn-{v}", r#type: "button", "data-testid": "g-btn-{v}", "Save" }
                }
            }
        }
        Demo { title: "Disabled",
            div { class: "row wide",
                for v in VARIANTS {
                    button { key: "{v}", class: "btn btn-{v}", r#type: "button", disabled: true, "data-testid": "g-btn-{v}-disabled", "Save" }
                }
            }
        }
        div { class: "demo-row",
            Demo { title: "Small",
                div { class: "row", button { class: "btn btn-default btn-sm", r#type: "button", "data-testid": "g-btn-sm", "Small" } }
            }
            Demo { title: "With an icon",
                div { class: "row", button { class: "btn btn-default", r#type: "button", "data-testid": "g-btn-icon", {icons::icon("plus", 16)} span { "New item" } } }
            }
            Demo { title: "Danger",
                div { class: "row", button { class: "btn btn-danger-filled", r#type: "button", "data-testid": "g-btn-danger", "Delete" } }
            }
            Demo { title: "Loading",
                div { class: "row",
                    // Waiting: the colours stay, a ring turns, and the button takes no click (aria-disabled keeps it in the tab order).
                    button { class: "btn btn-filled loading", r#type: "button", "aria-busy": "true", "aria-disabled": "true", "data-testid": "g-btn-loading",
                        // A sample that turns for ever: the wait for a still page ignores it.
                        "data-ambient": "true",
                        span { class: "spinner", "aria-hidden": "true" } span { {t!("common-saving")} } }
                }
            }
        }
    }
}

#[component]
fn IconDemos() -> Element {
    rsx! {
        Demo { title: "Variants",
            div { class: "row wide",
                for v in VARIANTS {
                    button { key: "{v}", class: "btn btn-{v} icon-btn", r#type: "button", "aria-label": "Settings", "data-testid": "g-ai-{v}", {icons::icon("settings", 16)} }
                }
            }
        }
        Demo { title: "Disabled",
            div { class: "row wide",
                for v in VARIANTS {
                    button { key: "{v}", class: "btn btn-{v} icon-btn", r#type: "button", disabled: true, "aria-label": "Settings", "data-testid": "g-ai-{v}-disabled", {icons::icon("settings", 16)} }
                }
            }
        }
        Demo { title: "Sizes",
            div { class: "row", "data-layout-ok": "rows: a row of sizes shows each size, so the buttons differ in height on purpose",
                button { class: "btn btn-subtle icon-btn sm", r#type: "button", "aria-label": "Settings", "data-testid": "g-ai-sm", {icons::icon("settings", 14)} }
                button { class: "btn btn-default icon-btn lg", r#type: "button", "aria-label": "Settings", "data-testid": "g-ai-lg", {icons::icon("settings", 16)} }
            }
        }
    }
}

#[component]
fn BadgeDemos() -> Element {
    rsx! {
        Demo { title: "Variants",
            div { class: "row wide",
                span { class: "badge filled", "data-testid": "g-badge-filled", "Published" }
                span { class: "badge accent", "data-testid": "g-badge-light", "Published" }
                span { class: "badge outline", "data-testid": "g-badge-outline", "Published" }
                span { class: "badge with-dot", "data-testid": "g-badge-dot", "Published" }
                span { class: "badge default", "data-testid": "g-badge-default", "Published" }
            }
        }
        Demo { title: "Colours",
            div { class: "row wide",
                span { class: "badge green", "Active" }
                span { class: "badge red", "Suspended" }
                span { class: "badge orange", "Draft" }
                span { class: "badge", "Archived" }
            }
        }
        Demo { title: "Sizes",
            div { class: "row wide",
                span { class: "badge accent sm", "data-testid": "g-badge-sm", "Small" }
                span { class: "badge accent lg", "data-testid": "g-badge-lg", "Large" }
            }
        }
    }
}

#[component]
fn CopyDemos() -> Element {
    rsx! {
        div { class: "demo-row",
            Demo { title: "Copy",
                div { class: "row", CopyButton { text: "https://example.com/admin", testid: "g-copy" } }
            }
            Demo { title: "Copied",
                div { class: "row", CopyButton { text: "https://example.com/admin", copied: true, testid: "g-copy-copied" } }
            }
            Demo { title: "Icon only, with its tooltip",
                div { class: "row",
                    CopyButton { text: "hla_example", icon_only: true, testid: "g-copy-icon" }
                    span { class: "tooltip sample", role: "tooltip", "data-testid": "g-copy-tip", {t!("components-copy-button-copy")} }
                }
            }
            Demo { title: "Disabled",
                div { class: "row", CopyButton { text: "", disabled: true, testid: "g-copy-disabled" } }
            }
        }
    }
}

#[component]
fn KbdDemos() -> Element {
    rsx! {
        Demo { title: "Keys in a sentence",
            p { style: "margin:0",
                "Press " Kbd { testid: "g-kbd", "Ctrl" } " + " Kbd { "K" } " to search, or " Kbd { "Esc" } " to close."
            }
        }
    }
}

#[component]
pub fn ActionSections() -> Element {
    rsx! {
        Section { id: "buttons", title: "Button", note: "Filled for the main action, light, outline, subtle and default for the others; disabled looks the same in every variant.", ButtonDemos {} }
        Section { id: "action-icons", title: "Icon button", note: "A square button with an icon, named for screen readers.", IconDemos {} }
        Section { id: "badges", title: "Badge", note: "A short label in sentence case: filled, light, outline, with a dot, or default.", BadgeDemos {} }
        Section { id: "copy", title: "Copy button", note: "Copies a value and says so on the button and to screen readers.", CopyDemos {} }
        Section { id: "kbd", title: "Keyboard key", note: "A key name drawn as a key.", KbdDemos {} }
    }
}
