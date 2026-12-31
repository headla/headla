//! The `slug` control (admin half): one line that is always a slug (issue #278). What is typed or pasted is turned into lower-case letters and
//! digits joined by single hyphens as it goes in (`headla_core::presentation::slug`, the same code the server holds the value to); the hyphen that ends
//! the text stays while it is typed, so a next word can start, and goes when the box is left.

use crate::components::TextField;
use crate::i18n::t;
use crate::presentation::shared::{Ctl, TextOptions};
use crate::presentation::{ControlView, Gallery};
use dioxus::prelude::*;
use headla_core::presentation::slug::{slugify, slugify_typing};

headla_core::registry_entry! {
    /// The view of the `slug` control.
    Slug: "slug"
}

impl ControlView for Slug {
    fn editor(&self, c: &Ctl) -> Element {
        let opts = TextOptions::of(&c.f);
        let Ctl {
            f,
            value,
            onchange,
            disabled,
            label,
            testid,
            help,
            ..
        } = c.clone();
        let (typed, left, current) = (onchange, onchange, value.clone());
        rsx! {
            TextField { label, value, required: f.required, description: help, testid, disabled, placeholder: opts.placeholder,
                max_length: opts.max_length.map(|n| n as u32),
                oninput: move |v: String| typed.call(slugify_typing(&v)),
                onblur: move |_| left.call(slugify(&current)) }
        }
    }

    fn help(&self) -> Option<String> {
        Some(t!("controls-slug-help"))
    }

    fn gallery(&self) -> Gallery {
        Gallery::control("slug", "string", serde_json::json!("getting-started"))
    }
}
