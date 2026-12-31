//! The one draft of the Settings page (issue #106): what every section shows is held here, so one save bar can say whether
//! anything changed and send one change for all sections. Each section keeps its own rule for what counts as a change
//! (`project::changes`, `session::changes`, `email::changes`); this file puts them together.

use super::email::{self, MailForm};
use super::{files, lock, project, session};
use headla_wire::settings::{Settings, SettingsChange};

/// What the sections show, as typed.
#[derive(Clone, Default, PartialEq, Debug)]
pub struct Draft {
    pub name: String,
    pub language: String,
    /// The default time zone (empty: each person's browser).
    pub zone: String,
    pub min_length: String,
    pub breach: bool,
    pub session: [String; 3],
    /// The account lock: failed sign-ins that lock an account, and the minutes it stays locked.
    pub lock: [String; 2],
    pub mail: MailForm,
    /// The new mail password, typed; never part of the saved settings.
    pub password: String,
    pub picture: String,
    pub side: String,
    /// Photos keep their camera data.
    pub camera: bool,
}

fn number(n: Option<u32>) -> String {
    n.map(|n| n.to_string()).unwrap_or_default()
}

impl Draft {
    /// The draft that shows the saved settings.
    pub fn from_saved(s: &Settings) -> Draft {
        let text = |v: &Option<String>| v.clone().unwrap_or_default();
        Draft {
            name: text(&s.project_name),
            language: text(&s.default_language),
            zone: s.default_time_zone.clone().flatten().unwrap_or_default(),
            min_length: number(s.password_min_length),
            breach: s.check_breached_passwords.unwrap_or(false),
            session: [
                number(s.session_idle_hours),
                number(s.session_absolute_days),
                number(s.session_unremembered_hours),
            ],
            lock: [
                number(s.account_lock_failures),
                number(s.account_lock_minutes),
            ],
            mail: MailForm {
                host: text(&s.smtp_host),
                port: s.smtp_port.map(|p| p.to_string()).unwrap_or_default(),
                security: text(&s.smtp_security),
                username: text(&s.smtp_username),
                from: text(&s.mail_from),
            },
            password: String::new(),
            picture: s.signin_image_url.clone().flatten().unwrap_or_default(),
            side: s
                .signin_image_side
                .clone()
                .unwrap_or_else(|| "right".into()),
            camera: s.keep_camera_data.unwrap_or(false),
        }
    }
}

/// Is the setting readable by anyone, signed in or not? (`headla_core::settings::PUBLIC_FIELDS`, the server's own list.)
pub fn is_public(key: &str) -> bool {
    headla_core::settings::PUBLIC_FIELDS.contains(&key)
}

/// The name a grant to change the settings gives the setting `key` of the form (issue #1249): the mail password is written as `smtp_password`
/// and listed as `smtp_password_set`, the name its answer has; every other setting has the same name in both.
pub fn grant_name(key: &str) -> &str {
    if key == "smtp_password" {
        "smtp_password_set"
    } else {
        key
    }
}

/// The fields of `a`, and those of `b` that `a` does not set.
fn merge(a: Settings, b: Settings) -> Settings {
    Settings {
        project_name: a.project_name.or(b.project_name),
        default_language: a.default_language.or(b.default_language),
        default_time_zone: a.default_time_zone.or(b.default_time_zone),
        signin_image_url: a.signin_image_url.or(b.signin_image_url),
        signin_image_side: a.signin_image_side.or(b.signin_image_side),
        password_min_length: a.password_min_length.or(b.password_min_length),
        check_breached_passwords: a.check_breached_passwords.or(b.check_breached_passwords),
        two_factor_offer_closed: a.two_factor_offer_closed.or(b.two_factor_offer_closed),
        session_idle_hours: a.session_idle_hours.or(b.session_idle_hours),
        session_absolute_days: a.session_absolute_days.or(b.session_absolute_days),
        session_unremembered_hours: a
            .session_unremembered_hours
            .or(b.session_unremembered_hours),
        account_lock_failures: a.account_lock_failures.or(b.account_lock_failures),
        account_lock_minutes: a.account_lock_minutes.or(b.account_lock_minutes),
        smtp_host: a.smtp_host.or(b.smtp_host),
        smtp_port: a.smtp_port.or(b.smtp_port),
        smtp_security: a.smtp_security.or(b.smtp_security),
        smtp_username: a.smtp_username.or(b.smtp_username),
        smtp_password_set: a.smtp_password_set.or(b.smtp_password_set),
        mail_from: a.mail_from.or(b.mail_from),
        keep_camera_data: a.keep_camera_data.or(b.keep_camera_data),
        // No setting: a change never holds it.
        secret_warning: None,
        // A value a section sends as typed (a number box that holds no number) is kept too.
        other: a.other.into_iter().chain(b.other).collect(),
    }
}

/// The sign-in picture and its side: only when the person may read them (the saved settings hold them) and they differ.
fn signin_changes(saved: &Settings, picture: &str, side: &str) -> Settings {
    let url = picture.trim();
    let now = saved.signin_image_url.clone().flatten().unwrap_or_default();
    Settings {
        signin_image_url: saved
            .signin_image_url
            .as_ref()
            .filter(|_| now != url)
            .map(|_| Some(url.to_string()).filter(|u| !u.is_empty())),
        signin_image_side: saved
            .signin_image_side
            .as_deref()
            .filter(|now| *now != side)
            .map(|_| side.to_string()),
        ..Settings::default()
    }
}

/// The one change that saves the draft: only what differs from the saved settings.
pub fn changes(saved: &Settings, d: &Draft) -> SettingsChange {
    let project = project::changes(saved, &d.name, &d.language, (&d.min_length, d.breach));
    let sessions = session::changes(saved, &d.session);
    let lock = lock::changes(saved, &d.lock);
    // Someone who may not read the email settings sends none.
    let mail = if saved.smtp_host.is_some() {
        email::changes(saved, &d.mail, &d.password)
    } else {
        SettingsChange::default()
    };
    let settings = [sessions.settings, lock.settings, mail.settings]
        .into_iter()
        .chain([
            signin_changes(saved, &d.picture, &d.side),
            project::zone_change(saved, &d.zone),
            files::changes(saved, d.camera),
        ])
        .fold(project.settings, merge);
    SettingsChange {
        settings,
        smtp_password: mail.smtp_password,
    }
}

/// Has anything been changed since the settings were read?
pub fn is_dirty(saved: &Settings, d: &Draft) -> bool {
    !changes(saved, d).is_empty()
}

#[cfg(test)]
#[path = "draft_tests.rs"]
mod tests;
