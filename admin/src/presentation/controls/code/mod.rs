//! The `code` control (admin half): text in a monospace editor with line numbers (`editor.rs`). For
//! JSON it says at once whether the text parses.

mod editor;

use crate::presentation::shared::{labeled, Ctl};
use crate::util::options::read;
use crate::presentation::{ControlView, Gallery};
use dioxus::prelude::*;
use editor::CodeEditor;

/// The options of the `code` control.
#[derive(Default)]
struct Options {
    language: String,
    /// Number the lines (the default).
    line_numbers: Option<bool>,
    /// The height in rows (10 when not set).
    rows: Option<u64>,
}

headla_wire::json_read!(Options {
    language: default,
    line_numbers,
    rows
});

headla_core::registry_entry! {
    /// The view of the `code` control.
    Code: "code"
}

impl ControlView for Code {
    fn editor(&self, c: &Ctl) -> Element {
        let opts: Options = read(&c.f.control_options);
        let Ctl { value, onchange, disabled, label, testid, .. } = c.clone();
        labeled(
            c,
            rsx! { CodeEditor { value, onchange, label, language: opts.language, numbers: opts.line_numbers.unwrap_or(true), rows: opts.rows.map_or(10, |n| n as u32), testid, disabled } },
        )
    }

    fn wide(&self) -> bool {
        true
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("code", "json", serde_json::json!({"a": 1})).options(serde_json::json!({"language": "json"}))
    }
}
