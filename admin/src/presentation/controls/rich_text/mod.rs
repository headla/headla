//! The `rich-text` control (admin half): formatted text edited in place with an icon toolbar (`tools.rs`) and a link form (`link.rs`), both drawn by `editor.rs`.
//! The value is HTML, which the server sanitises when it is written and the editor sanitises again before
//! it shows it.

mod editor;
mod link;
pub(crate) mod tools;

use crate::presentation::shared::{labeled, Ctl};
use crate::util::options::read;
use crate::presentation::{ControlView, Gallery};
use dioxus::prelude::*;
use editor::RichEditor;

/// The options of the `rich-text` control.
#[derive(Default)]
struct Options {
    placeholder: String,
}

headla_wire::json_read!(Options { placeholder: default });

headla_core::registry_entry! {
    /// The view of the `rich-text` control.
    RichText: "rich-text"
}

impl ControlView for RichText {
    fn editor(&self, c: &Ctl) -> Element {
        let Ctl { f, value, onchange, disabled, label, testid, .. } = c.clone();
        let placeholder = read::<Options>(&f.control_options).placeholder;
        labeled(c, rsx! { RichEditor { value, onchange, label, placeholder, testid, disabled } })
    }

    fn wide(&self) -> bool {
        true
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("rich-text", "text", serde_json::json!("<p>Some <strong>bold</strong> text</p>"))
    }
}
