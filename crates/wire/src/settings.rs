//! The shapes of `/settings`, `/server/info` and `/server/health`: the settings a caller may see, what changes them, the project line
//! of the server and its health.
//!
//! The settings are kept by sections (project, security, email, …) and each section shows only the fields the caller may read, so
//! every field is optional here. A field a section adds later is not lost: it is kept in `other` and written back as it came, so a
//! new section needs no edit to this file.

use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// The settings the caller may see (`GET /settings`, and the answer of a change), or what a change holds.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Settings {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default_language: Option<String>,
    /// The time zone of people who chose none (issue #109). `null`: the field is shown and each browser's own zone is used.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>))]
    pub default_time_zone: Option<Option<String>>,
    /// `null`: the field is shown and there is no picture.
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(value_type = Option<String>))]
    pub signin_image_url: Option<Option<String>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub signin_image_side: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub password_min_length: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub check_breached_passwords: Option<bool>,
    /// The offer to require two-factor sign-in of administrators was answered (issue #1513).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub two_factor_offer_closed: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_idle_hours: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_absolute_days: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub session_unremembered_hours: Option<u32>,
    /// Failed sign-ins of one account that lock it (issue #283).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_lock_failures: Option<u32>,
    /// Minutes an account stays locked.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub account_lock_minutes: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub smtp_host: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub smtp_port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub smtp_security: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub smtp_username: Option<String>,
    /// Whether a password is saved (the password itself is never shown).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub smtp_password_set: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mail_from: Option<String>,
    /// Photos keep what their camera wrote beside the picture: the place, the time, the device (issue #1515).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub keep_camera_data: Option<bool>,
    /// No setting: what is wrong with where the server secret is kept, and the way out. Only while something is, and only for a signed-in
    /// caller who may read every setting (issue #1503).
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(nullable = false))]
    pub secret_warning: Option<String>,
    /// Fields of sections this shape does not know yet.
    // The OpenAPI document describes them as `additionalProperties`, so a checker or a client made from it reads `Settings`
    // as open to them (#829).
    #[serde(flatten)]
    pub other: Map<String, Value>,
}

/// `PATCH /settings`: the settings that change (what is left out stays) and, write only, the SMTP password.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SettingsChange {
    #[serde(flatten)]
    pub settings: Settings,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub smtp_password: Option<String>,
}

impl std::fmt::Debug for SettingsChange {
    /// The password is left out: `{:?}` in a log line or a panic message must not write it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SettingsChange")
            .field("settings", &self.settings)
            .field(
                "smtp_password",
                &self.smtp_password.as_ref().map(|_| "[redacted]"),
            )
            .finish()
    }
}

impl SettingsChange {
    /// Nothing changes (so there is nothing to send).
    pub fn is_empty(&self) -> bool {
        *self == SettingsChange::default()
    }
}

/// `POST /settings/mail/test`: where to send it (empty: the signed-in person).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TestMail {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub to: Option<String>,
}

/// The answer of `POST /settings/mail/test`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TestMailQueued {
    pub queued: bool,
    pub to: String,
}

/// The project line of `GET /server/info`.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ProjectLine {
    pub project_name: String,
}

/// `GET /server/info`: the project line for everybody; the version, the storage and the cache only for a signed-in caller who may
/// read the project settings, and left out for anybody else (issue #1374).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ServerInfo {
    pub project: ProjectLine,
    /// A demo project (made with `--demo`).
    pub demo: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(nullable = false))]
    pub version: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(nullable = false))]
    pub storage: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    #[cfg_attr(feature = "openapi", schema(nullable = false))]
    pub cache: Option<String>,
}

/// What each part of the server says about itself.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Checks {
    pub postgres: String,
    pub redis: String,
}

/// `GET /server/health` (the body is this, with no `data` around it).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Health {
    pub status: String,
    pub checks: Checks,
}

crate::json_read!(Settings {
    project_name,
    default_language,
    default_time_zone: nullable,
    signin_image_url: nullable,
    signin_image_side,
    password_min_length,
    check_breached_passwords,
    two_factor_offer_closed,
    session_idle_hours,
    session_absolute_days,
    session_unremembered_hours,
    account_lock_failures,
    account_lock_minutes,
    smtp_host,
    smtp_port,
    smtp_security,
    smtp_username,
    smtp_password_set,
    mail_from,
    keep_camera_data,
    secret_warning,
    other: rest
});

crate::json_read!(ProjectLine { project_name });

crate::json_read!(ServerInfo {
    project,
    demo: default,
    version,
    storage,
    cache
});

crate::json_read!(Checks { postgres, redis });

crate::json_read!(Health { status, checks });

crate::json_read!(TestMailQueued { queued, to });
#[cfg(test)]
mod tests {
    use super::*;
    use crate::recorded::round_trip;

    /// What the server answered for an administrator, recorded.
    const ALL: &str = r#"{"check_breached_passwords":true,"default_language":"en","default_time_zone":null,"keep_camera_data":false,"mail_from":"team@example.com","password_min_length":15,"project_name":"Headla","secret_warning":"Set HEADLA_SECRET.","session_absolute_days":30,"session_idle_hours":24,"session_unremembered_hours":12,"signin_image_side":"left","signin_image_url":null,"smtp_host":"smtp.example.com","smtp_password_set":true,"smtp_port":587,"smtp_security":"starttls","smtp_username":"mailer","two_factor_offer_closed":true}"#;
    /// The same project for someone who is not signed in.
    const PUBLIC: &str = r#"{"default_language":"en","default_time_zone":"Asia/Yangon","project_name":"Headla","signin_image_side":"left","signin_image_url":"https://example.com/a.png"}"#;

    #[test]
    fn the_settings_of_an_administrator_are_read_and_written_as_the_server_wrote_them() {
        let s: Settings = round_trip(ALL);
        assert_eq!(s.smtp_port, Some(587));
        assert_eq!(s.secret_warning.as_deref(), Some("Set HEADLA_SECRET."));
        assert_eq!(s.signin_image_url, Some(None), "null is a picture of none");
        assert_eq!(
            s.default_time_zone,
            Some(None),
            "null is each browser's own zone"
        );
        assert!(
            s.other.is_empty(),
            "every field has its place: {:?}",
            s.other
        );
    }

    #[test]
    fn what_a_caller_may_not_see_is_absent_and_stays_absent() {
        let s: Settings = round_trip(PUBLIC);
        assert_eq!(s.password_min_length, None);
        assert_eq!(s.default_time_zone, Some(Some("Asia/Yangon".into())));
        assert_eq!(
            s.signin_image_url,
            Some(Some("https://example.com/a.png".into()))
        );
        let none: Settings = serde_json::from_str("{}").unwrap();
        assert_eq!(none.signin_image_url, None, "absent is not null");
        assert_eq!(serde_json::to_string(&none).unwrap(), "{}");
    }

    #[test]
    fn a_field_of_a_section_added_later_is_kept() {
        let text = r#"{"project_name":"Headla","storage_quota_mb":512}"#;
        let s: Settings = round_trip(text);
        assert_eq!(s.other["storage_quota_mb"], 512);
    }

    #[test]
    fn a_change_holds_only_what_changes_and_never_prints_the_password() {
        assert!(SettingsChange::default().is_empty());
        let change = SettingsChange {
            settings: Settings {
                smtp_port: Some(465),
                signin_image_url: Some(None),
                ..Settings::default()
            },
            smtp_password: Some("hunter2hunter2".into()),
        };
        assert!(!change.is_empty());
        assert_eq!(
            serde_json::to_string(&change).unwrap(),
            r#"{"signin_image_url":null,"smtp_port":465,"smtp_password":"hunter2hunter2"}"#
        );
        assert!(!format!("{change:?}").contains("hunter2"));
    }

    #[test]
    fn the_server_line_the_health_and_the_test_mail_are_read_as_recorded() {
        let info: ServerInfo = round_trip(
            r#"{"project":{"project_name":"Headla"},"demo":false,"version":"0.1.0","storage":"postgres","cache":"redis"}"#,
        );
        assert_eq!(info.project.project_name, "Headla");
        assert_eq!(info.version.as_deref(), Some("0.1.0"));
        let public: ServerInfo = round_trip(r#"{"project":{"project_name":"Headla"},"demo":true}"#);
        assert!(public.demo && public.version.is_none());
        let health: Health = round_trip(
            r#"{"status":"ok","checks":{"postgres":"ok","redis":"down (reads go to Postgres)"}}"#,
        );
        assert_eq!(health.status, "ok");
        let queued: TestMailQueued = round_trip(r#"{"queued":true,"to":"a@b.c"}"#);
        assert!(queued.queued);
        assert_eq!(serde_json::to_string(&TestMail::default()).unwrap(), "{}");
    }
}
