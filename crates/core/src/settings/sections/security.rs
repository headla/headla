//! The `security` settings section: the shortest password, the breached-password check, the session
//! timeouts and the account lock. Readable only with a `select` grant on `headla:settings`.

use crate::auth::account_lock::LOCK_FIELDS;
use crate::auth::session_settings::SESSION_FIELDS;
use crate::error::FieldError;
use crate::presentation::Meta;
use crate::registry::Entry;
use crate::settings::checks::{check_length, keep};
use crate::settings::values::{add_in_visible_order, switch};
use crate::settings::{Settings, SettingsPatch, SettingsSection};
use serde_json::{json, Map, Value};

/// The names of the section, in order.
const FIELDS: [&str; 8] = [
    "password_min_length",
    "check_breached_passwords",
    "two_factor_offer_closed",
    "session_idle_hours",
    "session_absolute_days",
    "session_unremembered_hours",
    "account_lock_failures",
    "account_lock_minutes",
];

/// The security section.
#[derive(Debug)]
pub struct Security;

pub static ENTRY: Security = Security;

impl Entry for Security {
    fn id(&self) -> &'static str {
        "security"
    }

    fn order(&self) -> u16 {
        20
    }
}

impl SettingsSection for Security {
    fn meta(&self) -> Meta {
        Meta {
            label: "Security",
            description: "Passwords and how long a person stays signed in.",
            icon: "shield-check",
        }
    }

    fn keys(&self) -> &'static [&'static str] {
        &FIELDS
    }

    fn to_json(&self, s: &Settings, visible: &[&str], out: &mut Map<String, Value>) {
        let all = json!({
            "password_min_length": s.password_min_length,
            "check_breached_passwords": s.check_breached_passwords,
            "two_factor_offer_closed": s.two_factor_offer_closed,
        });
        add_in_visible_order(visible, &all, out);
        s.session.add_to_json(visible, out);
        s.lock.add_to_json(visible, out);
    }

    fn set(&self, patch: &mut SettingsPatch, key: &str, v: &Value) -> Result<(), String> {
        match key {
            "password_min_length" => {
                patch.password_min_length = v.as_u64().and_then(|n| u32::try_from(n).ok());
                if patch.password_min_length.is_none() {
                    return Err("Must be a whole number.".into());
                }
                Ok(())
            }
            "check_breached_passwords" => {
                patch.check_breached_passwords = v.as_bool();
                switch(v)
            }
            "two_factor_offer_closed" => {
                patch.two_factor_offer_closed = v.as_bool();
                switch(v)
            }
            session if SESSION_FIELDS.contains(&session) => {
                patch.session.set(session, v).map_err(String::from)
            }
            lock if LOCK_FIELDS.contains(&lock) => patch.lock.set(lock, v).map_err(String::from),
            _ => Ok(()),
        }
    }

    fn touched(&self, p: &SettingsPatch) -> Vec<&'static str> {
        let mut fields: Vec<&'static str> = FIELDS
            .iter()
            .zip([
                p.password_min_length.is_some(),
                p.check_breached_passwords.is_some(),
                p.two_factor_offer_closed.is_some(),
            ])
            .filter(|(_, t)| *t)
            .map(|(f, _)| *f)
            .collect();
        fields.extend(p.session.fields());
        fields.extend(p.lock.fields());
        fields
    }

    fn apply(
        &self,
        p: &SettingsPatch,
        current: &Settings,
        out: &mut Settings,
        errors: &mut Vec<FieldError>,
    ) {
        if let Some(v) = p.password_min_length {
            keep(&mut out.password_min_length, check_length(v), errors);
        }
        if let Some(v) = p.check_breached_passwords {
            out.check_breached_passwords = v;
        }
        if let Some(v) = p.two_factor_offer_closed {
            out.two_factor_offer_closed = v;
        }
        out.session = p.session.apply(&current.session, errors);
        out.lock = p.lock.apply(&current.lock, errors);
    }
}
