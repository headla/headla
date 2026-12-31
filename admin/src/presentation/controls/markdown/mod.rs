//! The `markdown` control (admin half): a text area and a live preview of what the text will look like, one at a time
//! behind Write and Preview tabs (side by side on request, issue #267). The editor is `control.rs`, what shows when is
//! `mode.rs`, the side-by-side menu is `menu.rs`; the preview is drawn from elements, never from an HTML string (`view.rs`
//! from the tree of `tree.rs`).

mod control;
mod menu;
mod mode;
mod tree;
mod view;

use crate::i18n::t;
use crate::presentation::shared::Ctl;
use crate::presentation::{ControlView, Gallery};
use control::MarkdownControl;
use dioxus::prelude::*;

headla_core::registry_entry! {
    /// The view of the `markdown` control.
    Markdown: "markdown"
}

impl ControlView for Markdown {
    fn summary(&self, text: &str) -> Option<Element> {
        Some(rsx! { view::MarkdownView { text: text.to_string() } })
    }

    /// The source: the preview shows the words of a link and of a picture, not their addresses.
    fn exact(&self, text: &str) -> Option<Element> {
        Some(rsx! { span { class: "value-source", "{text}" } })
    }

    fn editor(&self, c: &Ctl) -> Element {
        let Ctl { f, value, onchange, disabled, label, testid, help, .. } = c.clone();
        rsx! { MarkdownControl { label, value, required: f.required, description: help, testid, disabled, options: f.control_options, onchange } }
    }

    fn wide(&self) -> bool {
        true
    }

    fn help(&self) -> Option<String> {
        Some(t!("controls-markdown-help"))
    }

    fn help_is_for_writing(&self) -> bool {
        true
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("markdown", "text", serde_json::json!(t!("controls-markdown-some-bold-words-and-link")))
    }
}
