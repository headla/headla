//! The built-in email templates: one folder per template in this folder, with `mod.rs` (its id and variables),
//! `en.txt` and `en.html`; the list is generated from the folder (`headla-registry-build`), so a new template is
//! a new folder and edits no existing file.

use crate::templates::TemplateSpec;
use headla_core::Registry;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/templates.rs"));

/// The built-in templates, as a registry of their own.
pub fn builtin() -> Registry<dyn TemplateSpec> {
    Registry::new(entries())
}

/// The built-in templates as one shared value.
pub fn shared() -> &'static Registry<dyn TemplateSpec> {
    static SHARED: OnceLock<Registry<dyn TemplateSpec>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}
