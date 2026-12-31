//! The `project` settings section: the name of the project, its default language and time zone, and the sign-in picture.

use crate::error::FieldError;
use crate::presentation::Meta;
use crate::registry::Entry;
use crate::settings::checks::{
    check_language, check_name, check_picture_field, check_side, check_zone, keep,
};
use crate::settings::values::add_in_visible_order;
use crate::settings::{Settings, SettingsPatch, SettingsSection};
use serde_json::{json, Map, Value};

/// The names of the section, in order; all of them are public (the sign-in page needs them, and every signed-in person the time
/// zone).
const FIELDS: [&str; 5] = [
    "project_name",
    "default_language",
    "default_time_zone",
    "signin_image_url",
    "signin_image_side",
];

/// The project section.
#[derive(Debug)]
pub struct Project;

pub static ENTRY: Project = Project;

impl Entry for Project {
    fn id(&self) -> &'static str {
        "project"
    }

    fn order(&self) -> u16 {
        10
    }
}

impl SettingsSection for Project {
    fn meta(&self) -> Meta {
        Meta {
            label: "Project",
            description: "The name of the project, its language and time zone, and the sign-in picture.",
            icon: "folder",
        }
    }

    fn keys(&self) -> &'static [&'static str] {
        &FIELDS
    }

    fn public(&self) -> &'static [&'static str] {
        &FIELDS
    }

    fn to_json(&self, s: &Settings, visible: &[&str], out: &mut Map<String, Value>) {
        let all = json!({
            "project_name": s.project_name,
            "default_language": s.default_language,
            "default_time_zone": s.default_time_zone,
            "signin_image_url": s.signin_image_url,
            "signin_image_side": s.signin_image_side,
        });
        add_in_visible_order(visible, &all, out);
    }

    fn set(&self, patch: &mut SettingsPatch, key: &str, v: &Value) -> Result<(), String> {
        let text = || v.as_str().map(String::from);
        match key {
            "project_name" => patch.project_name = text(),
            "default_language" => patch.default_language = text(),
            "signin_image_side" => patch.signin_image_side = text(),
            "signin_image_url" if v.is_null() => patch.signin_image_url = Some(None),
            "signin_image_url" => patch.signin_image_url = text().map(Some),
            _ if v.is_null() => patch.default_time_zone = Some(None),
            _ => patch.default_time_zone = text().map(Some),
        }
        let typed = if key == "signin_image_url" || key == "default_time_zone" {
            v.is_null() || v.is_string()
        } else {
            v.is_string()
        };
        if typed {
            Ok(())
        } else {
            Err("Must be text.".into())
        }
    }

    fn touched(&self, p: &SettingsPatch) -> Vec<&'static str> {
        let touched = [
            p.project_name.is_some(),
            p.default_language.is_some(),
            p.default_time_zone.is_some(),
            p.signin_image_url.is_some(),
            p.signin_image_side.is_some(),
        ];
        FIELDS
            .iter()
            .zip(touched)
            .filter(|(_, t)| *t)
            .map(|(f, _)| *f)
            .collect()
    }

    fn apply(
        &self,
        p: &SettingsPatch,
        _current: &Settings,
        out: &mut Settings,
        errors: &mut Vec<FieldError>,
    ) {
        if let Some(v) = &p.project_name {
            keep(&mut out.project_name, check_name(v), errors);
        }
        if let Some(v) = &p.default_language {
            keep(&mut out.default_language, check_language(v), errors);
        }
        if let Some(v) = &p.default_time_zone {
            keep(&mut out.default_time_zone, check_zone(v.as_deref()), errors);
        }
        if let Some(v) = &p.signin_image_url {
            keep(
                &mut out.signin_image_url,
                check_picture_field(v.as_deref()),
                errors,
            );
        }
        if let Some(v) = &p.signin_image_side {
            keep(&mut out.signin_image_side, check_side(v), errors);
        }
    }
}
