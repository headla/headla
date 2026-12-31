//! The `email` settings section: the mail server and the from address. The password of the server is write
//! only: a request has `smtp_password`, an answer says whether one is set (`smtp_password_set`). Readable only
//! with a `select` grant on `headla:settings`.

use crate::error::FieldError;
use crate::presentation::Meta;
use crate::registry::Entry;
use crate::settings::{Settings, SettingsPatch, SettingsSection};
use serde_json::{Map, Value};

/// The request keys of the section.
const KEYS: [&str; 6] = [
    "smtp_host",
    "smtp_port",
    "smtp_security",
    "smtp_username",
    "smtp_password",
    "mail_from",
];

/// The names the section shows, in order.
const FIELDS: [&str; 6] = [
    "smtp_host",
    "smtp_port",
    "smtp_security",
    "smtp_username",
    "smtp_password_set",
    "mail_from",
];

/// The email section.
#[derive(Debug)]
pub struct Email;

pub static ENTRY: Email = Email;

impl Entry for Email {
    fn id(&self) -> &'static str {
        "email"
    }

    fn order(&self) -> u16 {
        30
    }
}

impl SettingsSection for Email {
    fn meta(&self) -> Meta {
        Meta {
            label: "Email",
            description: "The mail server and the address mail is sent from.",
            icon: "mail",
        }
    }

    fn keys(&self) -> &'static [&'static str] {
        &KEYS
    }

    fn fields(&self) -> &'static [&'static str] {
        &FIELDS
    }

    fn to_json(&self, s: &Settings, visible: &[&str], out: &mut Map<String, Value>) {
        s.mail.add_to_json(visible, out);
    }

    fn set(&self, patch: &mut SettingsPatch, key: &str, v: &Value) -> Result<(), String> {
        patch.mail.set(key, v).map_err(String::from)
    }

    fn touched(&self, p: &SettingsPatch) -> Vec<&'static str> {
        p.mail.fields()
    }

    fn apply(
        &self,
        p: &SettingsPatch,
        current: &Settings,
        out: &mut Settings,
        errors: &mut Vec<FieldError>,
    ) {
        out.mail = p.mail.apply(&current.mail, errors);
    }
}
