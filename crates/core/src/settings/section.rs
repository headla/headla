//! A section of the settings: a group of settings that is shown, read from a request, checked and granted
//! together (Project, Security, Email). The sections are a registry (`sections/`, one module per section, each
//! with `pub static ENTRY`; the list is generated from the folder by `headla-registry-build`). Storage stays one
//! row with one column for each setting, so column permissions work as they always did; the typed
//! [`Settings`] and [`SettingsPatch`] hold the values and ask the sections what to do with them. A new section
//! is a new module here, plus its values in the two structs.

use super::{Settings, SettingsPatch};
use crate::error::FieldError;
use crate::presentation::Meta;
use crate::registry::Entry;
use serde_json::{Map, Value};

/// A group of settings.
pub trait SettingsSection: Entry {
    /// What a person reads about the section (the Settings page lists the sections).
    fn meta(&self) -> Meta;

    /// The keys of a request body that belong to the section (the password of the mail server is
    /// `smtp_password`, which is write only).
    fn keys(&self) -> &'static [&'static str];

    /// The names the section shows and grants as columns, in order: its keys, unless one of them is write only.
    fn fields(&self) -> &'static [&'static str] {
        self.keys()
    }

    /// The names of those that anyone may read, signed in or not (the sign-in page needs them): none unless the section
    /// says so.
    fn public(&self) -> &'static [&'static str] {
        &[]
    }

    /// Add the visible settings of the section to `out`.
    fn to_json(&self, settings: &Settings, visible: &[&str], out: &mut Map<String, Value>);

    /// Read one key of a request body into `patch`; what is wrong is the message of the field.
    fn set(&self, patch: &mut SettingsPatch, key: &str, value: &Value) -> Result<(), String>;

    /// The names this change touches in the section.
    fn touched(&self, patch: &SettingsPatch) -> Vec<&'static str>;

    /// Apply the section's part of `patch` to `out` (a copy of `current`); what is not valid is added to
    /// `errors`.
    fn apply(
        &self,
        patch: &SettingsPatch,
        current: &Settings,
        out: &mut Settings,
        errors: &mut Vec<FieldError>,
    );
}
