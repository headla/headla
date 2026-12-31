//! Project settings: the typed `Settings` model (one row holds all of it), which
//! fields are public, and the rules a change has to meet. Also random tokens.

pub mod changers;
mod checks;
pub mod resources;
mod section;
pub mod sections;
pub mod values;

use self::checks::bad;
pub use self::checks::{check_picture, valid_language};
pub use self::section::SettingsSection;
use crate::auth::account_lock::{LockPatch, LockSettings};
use crate::auth::password_policy::{DEFAULT_MIN_WITHOUT_TWO_FACTOR, MAX_PASSWORD_LEN};
use crate::auth::session_settings::{SessionPatch, SessionSettings};
use crate::error::{ApiError, ApiResult, FieldError};
use crate::mail::settings::{MailPatch, MailSettings};
#[cfg(test)]
use serde_json::json;
use serde_json::{Map, Value};

/// Every project setting.
#[derive(Clone, Debug, PartialEq)]
pub struct Settings {
    pub project_name: String,
    /// A language code such as `en` or `pt-BR`.
    pub default_language: String,
    /// The time zone times are shown in for people who chose none (issue #109); None: each browser's own.
    pub default_time_zone: Option<String>,
    /// The sign-in page picture (None = Headla's own artwork).
    pub signin_image_url: Option<String>,
    /// Which side of the sign-in page the picture is on: `left` or `right`.
    pub signin_image_side: String,
    /// Shortest password of an account without two-factor sign-in (accounts with it need 12).
    pub password_min_length: u32,
    /// Ask the Pwned Passwords range service about new passwords (off: no outbound call).
    pub check_breached_passwords: bool,
    /// The setup's offer to require two-factor sign-in of administrators was answered (issue #1513): the notice comes once.
    pub two_factor_offer_closed: bool,
    /// How long a session lasts.
    pub session: SessionSettings,
    /// When an account is locked after failed sign-ins, and for how long.
    pub lock: LockSettings,
    /// Where and how email is sent.
    pub mail: MailSettings,
    /// Keep what a camera wrote beside a picture (the place, the time, the device) when the picture is uploaded (issue #1515).
    pub keep_camera_data: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            project_name: "Headla".into(),
            default_language: "en".into(),
            default_time_zone: None,
            signin_image_url: None,
            signin_image_side: "right".into(),
            password_min_length: DEFAULT_MIN_WITHOUT_TWO_FACTOR as u32,
            check_breached_passwords: false,
            two_factor_offer_closed: false,
            session: SessionSettings::default(),
            lock: LockSettings::default(),
            mail: MailSettings::default(),
            keep_camera_data: false,
        }
    }
}

/// Readable by anyone, signed in or not (the sign-in page needs them).
pub const PUBLIC_FIELDS: [&str; 5] = [
    "project_name",
    "default_language",
    "default_time_zone",
    "signin_image_url",
    "signin_image_side",
];

/// Readable only with a `select` grant on `headla:settings` (and its columns).
pub const PRIVATE_FIELDS: [&str; 15] = [
    "password_min_length",
    "check_breached_passwords",
    "two_factor_offer_closed",
    "session_idle_hours",
    "session_absolute_days",
    "session_unremembered_hours",
    "account_lock_failures",
    "account_lock_minutes",
    "smtp_host",
    "smtp_port",
    "smtp_security",
    "smtp_username",
    "smtp_password_set",
    "mail_from",
    "keep_camera_data",
];

/// Every setting.
pub const FIELDS: [&str; 20] = [
    "project_name",
    "default_language",
    "default_time_zone",
    "signin_image_url",
    "signin_image_side",
    "password_min_length",
    "check_breached_passwords",
    "two_factor_offer_closed",
    "session_idle_hours",
    "session_absolute_days",
    "session_unremembered_hours",
    "account_lock_failures",
    "account_lock_minutes",
    "smtp_host",
    "smtp_port",
    "smtp_security",
    "smtp_username",
    "smtp_password_set",
    "mail_from",
    "keep_camera_data",
];

/// Longest sign-in picture address accepted.
pub const MAX_PICTURE_URL_LEN: usize = 2048;
/// Longest project name accepted.
pub const MAX_NAME_LEN: usize = 100;
/// Bounds of the minimum password length.
pub const PASSWORD_LEN_RANGE: std::ops::RangeInclusive<u32> =
    (DEFAULT_MIN_WITHOUT_TWO_FACTOR as u32)..=(MAX_PASSWORD_LEN as u32);

impl Settings {
    /// The settings as JSON, only the named fields: each section adds its own.
    pub fn to_json(&self, visible: &[&str]) -> Value {
        let mut out = Map::new();
        for section in sections::shared().all() {
            section.to_json(self, visible, &mut out);
        }
        Value::Object(out)
    }
}

/// A change to the settings; None leaves a value as it is.
#[derive(Default, Debug, Clone, PartialEq)]
pub struct SettingsPatch {
    pub project_name: Option<String>,
    pub default_language: Option<String>,
    /// Some(None) goes back to each browser's own zone.
    pub default_time_zone: Option<Option<String>>,
    /// Some(None) goes back to Headla's own artwork.
    pub signin_image_url: Option<Option<String>>,
    pub signin_image_side: Option<String>,
    pub password_min_length: Option<u32>,
    pub check_breached_passwords: Option<bool>,
    pub two_factor_offer_closed: Option<bool>,
    /// The session timeouts.
    pub session: SessionPatch,
    /// The account lock.
    pub lock: LockPatch,
    /// The email settings.
    pub mail: MailPatch,
    pub keep_camera_data: Option<bool>,
}

impl SettingsPatch {
    /// The setting names this change touches.
    pub fn fields(&self) -> Vec<&'static str> {
        sections::shared()
            .all()
            .iter()
            .flat_map(|section| section.touched(self))
            .collect()
    }

    /// Read a request body. A value of the wrong type, or a setting that does
    /// not exist, is reported field by field.
    pub fn from_json(body: &Value) -> ApiResult<SettingsPatch> {
        let Some(obj) = body.as_object() else {
            return Err(ApiError::invalid_payload("The body must be a JSON object."));
        };
        let mut patch = SettingsPatch::default();
        let mut errors = vec![];
        for (key, v) in obj {
            let owner = sections::shared()
                .all()
                .iter()
                .find(|section| section.keys().contains(&key.as_str()));
            match owner {
                Some(section) => {
                    if let Err(why) = section.set(&mut patch, key, v) {
                        errors.push(bad(key, &why));
                    }
                }
                None => errors.push(bad(key, "This is not a setting.")),
            }
        }
        if errors.is_empty() {
            Ok(patch)
        } else {
            Err(ApiError::Invalid(errors))
        }
    }

    /// The settings after this change, or every field that is not valid.
    pub fn apply(&self, current: &Settings) -> ApiResult<Settings> {
        let (out, errors) = self.outcome(current);
        if errors.is_empty() {
            Ok(out)
        } else {
            Err(ApiError::Invalid(errors))
        }
    }

    /// The settings with every valid value of this change, and what is wrong with the others.
    fn outcome(&self, current: &Settings) -> (Settings, Vec<FieldError>) {
        let mut out = current.clone();
        let mut errors = vec![];
        for section in sections::shared().all() {
            section.apply(self, current, &mut out, &mut errors);
        }
        (out, errors)
    }
}

/// Random 64-character hex token (two random UUIDs, 244 random bits).
#[cfg(feature = "server")]
pub fn random_token() -> String {
    format!(
        "{}{}",
        uuid::Uuid::new_v4().simple(),
        uuid::Uuid::new_v4().simple()
    )
}

#[cfg(test)]
#[path = "settings_tests.rs"]
mod tests;
