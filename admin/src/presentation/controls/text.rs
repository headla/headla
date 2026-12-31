//! The `text` control (admin half): one line of text.

use crate::i18n::t;
use crate::components::{TextArea, TextField};
use crate::presentation::{ControlView, Gallery};
use crate::presentation::shared::{Ctl, TextOptions};
use dioxus::prelude::*;

headla_core::registry_entry! {
    /// The view of the `text` control.
    Text: "text"
}

impl ControlView for Text {
    fn editor(&self, c: &Ctl) -> Element {
        let opts = TextOptions::of(&c.f);
        let Ctl { f, value, onchange, disabled, label, testid, help, .. } = c.clone();
        // A value the person may only read wraps onto as many lines as it needs, so a long title is never cut at the edge of the box
        // (review of #555); one line high when it is short, like the box it stands for.
        if disabled {
            return rsx! { TextArea { label, value, required: f.required, description: help, testid, disabled, rows: 1, oninput: onchange } };
        }
        rsx! { TextField { label, value, required: f.required, description: help, testid, disabled, placeholder: opts.placeholder, max_length: opts.max_length.map(|n| n as u32), oninput: onchange } }
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("text", "string", serde_json::json!(t!("controls-text-some-text"))).options(serde_json::json!({"placeholder": "Type here"}))
    }
}
