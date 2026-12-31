//! The sections of the settings: one module per section in this folder, each with `pub static ENTRY` of a type that
//! implements `SettingsSection`; the list is generated from the folder (`headla-registry-build`), so a new
//! section is a new file here.

use crate::registry::Registry;
use crate::settings::SettingsSection;
use std::sync::OnceLock;

include!(concat!(env!("OUT_DIR"), "/sections.rs"));

/// The built-in sections, as a registry of their own.
pub fn builtin() -> Registry<dyn SettingsSection> {
    Registry::new(entries())
}

/// The built-in sections as one shared value.
pub fn shared() -> &'static Registry<dyn SettingsSection> {
    static SHARED: OnceLock<Registry<dyn SettingsSection>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

#[cfg(test)]
#[path = "sections_tests.rs"]
mod tests;
