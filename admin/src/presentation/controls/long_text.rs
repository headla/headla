//! The `long-text` control (admin half): several lines of text.

use crate::components::TextArea;
use crate::presentation::{ControlView, Gallery};
use crate::presentation::shared::{writing_hint, Ctl, TextOptions};
use dioxus::prelude::*;

headla_core::registry_entry! {
    /// The view of the `long-text` control.
    LongText: "long-text"
}

impl ControlView for LongText {
    fn editor(&self, c: &Ctl) -> Element {
        let opts = TextOptions::of(&c.f);
        let Ctl { f, value, onchange, disabled, label, testid, help, .. } = c.clone();
        rsx! { TextArea { label, value, required: f.required, description: help, testid, disabled, placeholder: writing_hint(&opts.placeholder, disabled), rows: opts.rows.map_or(6, |n| n as u32), oninput: onchange } }
    }

    fn wide(&self) -> bool {
        true
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("long-text", "text", serde_json::json!("Two lines\nof text"))
    }
}
