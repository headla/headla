//! The `files` settings section: what happens to a photo that is uploaded. Readable only with a `select` grant on `headla:settings`.

use crate::error::FieldError;
use crate::presentation::Meta;
use crate::registry::Entry;
use crate::settings::values::{add_visible, switch, touched};
use crate::settings::{Settings, SettingsPatch, SettingsSection};
use serde_json::{json, Map, Value};

/// The names of the section.
const FIELDS: [&str; 1] = ["keep_camera_data"];

/// The files section.
#[derive(Debug)]
pub struct Files;

pub static ENTRY: Files = Files;

impl Entry for Files {
    fn id(&self) -> &'static str {
        "files"
    }

    fn order(&self) -> u16 {
        40
    }
}

impl SettingsSection for Files {
    fn meta(&self) -> Meta {
        Meta {
            label: "Files",
            description: "What is kept of a photo that is uploaded.",
            icon: "image",
        }
    }

    fn keys(&self) -> &'static [&'static str] {
        &FIELDS
    }

    fn set(&self, patch: &mut SettingsPatch, _key: &str, v: &Value) -> Result<(), String> {
        patch.keep_camera_data = v.as_bool();
        switch(v)
    }

    fn to_json(&self, s: &Settings, visible: &[&str], out: &mut Map<String, Value>) {
        add_visible(visible, [(FIELDS[0], json!(s.keep_camera_data))], out);
    }

    fn touched(&self, p: &SettingsPatch) -> Vec<&'static str> {
        touched(&FIELDS, &[p.keep_camera_data.is_some()])
    }

    fn apply(
        &self,
        p: &SettingsPatch,
        _current: &Settings,
        out: &mut Settings,
        _errors: &mut Vec<FieldError>,
    ) {
        if let Some(v) = p.keep_camera_data {
            out.keep_camera_data = v;
        }
    }
}
