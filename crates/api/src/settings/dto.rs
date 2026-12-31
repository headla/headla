//! Settings, appearance, health and sign-in DTOs.

use headla_services::{Health, Visible};
use headla_wire::settings as wire;
use serde::Deserialize;
use serde_json::Value;

/// The settings the caller may see, as the wire shape. The sections of the settings choose the fields; one the shape does not know
/// is kept in `other`, so nothing a section shows is lost.
pub fn settings_wire(visible: &Visible) -> wire::Settings {
    let (settings, fields) = visible;
    let shown = settings.to_json(fields);
    serde_json::from_value(shown.clone()).unwrap_or_else(|_| wire::Settings {
        other: shown.as_object().cloned().unwrap_or_default(),
        ..wire::Settings::default()
    })
}

/// `GET/PATCH /settings`: the settings the caller may see, with the warning about the server secret when they are told one.
pub fn settings_json(visible: &Visible, secret_warning: Option<String>) -> Value {
    let answer = wire::Settings {
        secret_warning,
        ..settings_wire(visible)
    };
    serde_json::to_value(answer).unwrap_or(Value::Null)
}

/// The change of the settings a body holds (issue #233). The body is read as the `SettingsChange` of `headla-wire`; the ranges and
/// the other rules stay with the sections, which answer field by field. A body that is not that shape (a member of the wrong type)
/// is given to the sections as it came, so the person gets the problem of that field and not a general one; it is never accepted.
pub fn patch_of(body: &Value) -> Result<headla_core::SettingsPatch, headla_core::ApiError> {
    match serde_json::from_value::<headla_wire::settings::SettingsChange>(body.clone()) {
        Ok(change) => {
            let shape = serde_json::to_value(&change).map_err(|e| {
                headla_core::ApiError::invalid_payload(headla_core::items::shape_refusal(&e))
            })?;
            // The shape drops what it does not hold: a body that lost a member in the round trip goes to the sections as it came,
            // which refuse a member that is no setting and keep the ones only they know.
            if loses_members(body, &shape) {
                return headla_core::SettingsPatch::from_json(body);
            }
            headla_core::SettingsPatch::from_json(&shape)
        }
        Err(e) => headla_core::SettingsPatch::from_json(body).and(Err(
            headla_core::ApiError::invalid_payload(headla_core::items::shape_refusal(&e)),
        )),
    }
}

/// Whether `shape` lacks a member that `body` has.
fn loses_members(body: &Value, shape: &Value) -> bool {
    let (Some(body), Some(shape)) = (body.as_object(), shape.as_object()) else {
        return true;
    };
    body.keys().any(|key| !shape.contains_key(key))
}

/// What `GET /server/health` says.
pub fn health_wire(h: &Health) -> wire::Health {
    let ok = |b: bool| if b { "ok" } else { "down" };
    wire::Health {
        status: if h.postgres { "ok" } else { "error" }.into(),
        checks: wire::Checks {
            postgres: ok(h.postgres).into(),
            redis: if h.redis {
                "ok"
            } else {
                "down (reads go to Postgres)"
            }
            .into(),
        },
    }
}

/// `GET /server/health` body.
pub fn health_json(h: &Health) -> Value {
    serde_json::to_value(health_wire(h)).unwrap_or(Value::Null)
}

/// What `GET /server/info` says: the project line, and with `details` what runs the server too.
pub fn info_wire(project_name: String, demo: bool, details: bool) -> wire::ServerInfo {
    let told = |what: &str| details.then(|| what.to_string());
    wire::ServerInfo {
        project: wire::ProjectLine { project_name },
        demo,
        version: told(env!("CARGO_PKG_VERSION")),
        storage: told("postgres"),
        cache: told("redis"),
    }
}

pub use headla_wire::auth_body::Login as LoginBody;

/// `POST /auth/refresh` and `/auth/logout`
#[derive(Deserialize, Default, utoipa::ToSchema)]
#[serde(default)]
pub struct RefreshBody {
    pub refresh_token: String,
}

impl std::fmt::Debug for RefreshBody {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RefreshBody")
            .field("refresh_token", &"[redacted]")
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use headla_core::{Settings, FIELDS, PUBLIC_FIELDS};
    use serde_json::json;

    #[test]
    fn settings_json_has_only_the_visible_fields() {
        let visible: Visible = (Settings::default(), PUBLIC_FIELDS.to_vec());
        let v = settings_json(&visible, None);
        assert_eq!(v["project_name"], "Headla");
        assert!(v.get("password_min_length").is_none());
    }

    #[test]
    fn the_settings_are_the_wire_shape_with_nothing_left_over() {
        let all: Visible = (Settings::default(), FIELDS.to_vec());
        let shape = settings_wire(&all);
        assert!(shape.other.is_empty(), "{:?}", shape.other);
        assert_eq!(shape.smtp_port, Some(587));
        assert_eq!(settings_json(&all, None), all.0.to_json(&all.1));
        let public: Visible = (Settings::default(), PUBLIC_FIELDS.to_vec());
        assert_eq!(settings_json(&public, None), public.0.to_json(&public.1));
        assert_eq!(settings_wire(&public).smtp_port, None);
        // The warning about the server secret (issue #1503) is no setting, so it comes beside them and only when it is given.
        let warned = settings_json(&public, Some("Set one.".into()));
        assert_eq!(warned["secret_warning"], "Set one.");
        assert!(settings_json(&public, None).get("secret_warning").is_none());
    }

    // Closest test: `the_settings_are_the_wire_shape_with_nothing_left_over`, which holds the answer; this holds the body the admin
    // writes (`SettingsChange`), which the sections of the settings read by key (issue #233).
    #[test]
    fn a_body_the_admin_writes_is_accepted_as_a_change_of_the_settings() {
        let change = headla_wire::settings::SettingsChange {
            settings: wire::Settings {
                project_name: Some("Atlas".into()),
                signin_image_url: Some(None),
                password_min_length: Some(12),
                smtp_port: Some(2525),
                ..wire::Settings::default()
            },
            smtp_password: Some("pw".into()),
        };
        let patch = patch_of(&serde_json::to_value(&change).unwrap()).unwrap();
        assert_eq!(
            (
                patch.project_name.as_deref(),
                patch.signin_image_url,
                patch.password_min_length
            ),
            (Some("Atlas"), Some(None), Some(12))
        );
        assert_eq!(
            (patch.mail.port, patch.mail.password),
            (Some(2525), Some(Some("pw".into())))
        );
    }

    #[test]
    fn a_member_of_the_wrong_type_is_refused_with_the_problem_of_its_field() {
        let wrong = json!({"check_breached_passwords": "yes"});
        assert!(patch_of(&wrong).is_err());
        assert!(patch_of(&json!({"password_min_length": 12})).is_ok());
    }

    // Closest test: the one above, which holds the refusals of a body; this one is the member that no setting has.
    #[test]
    fn a_member_that_is_no_setting_is_refused() {
        assert!(patch_of(&json!({"not_a_setting": 1})).is_err());
        assert!(patch_of(&json!({"project_nmae": "Atlas"})).is_err());
        assert!(patch_of(&json!({"secret_warning": "none"})).is_err());
        assert!(patch_of(&json!({"project_name": "Atlas", "x": null})).is_err());
    }

    // Closest test: the one above, which holds the refusals; this one holds the check that decides between the shape and the body.
    #[test]
    fn a_body_loses_members_only_when_the_shape_lacks_one_of_its_keys() {
        let (body, same, fewer) = (
            json!({"a": 1, "b": 2}),
            json!({"a": 1, "b": 2}),
            json!({"a": 1}),
        );
        assert!(!loses_members(&body, &same));
        assert!(!loses_members(&body, &json!({"a": 1, "b": 2, "c": 3})));
        assert!(loses_members(&body, &fewer));
        assert!(!loses_members(&json!({}), &json!({})));
        assert!(loses_members(&json!([1]), &same) && loses_members(&body, &json!(null)));
    }

    #[test]
    fn the_server_line_names_the_project_and_the_version_only_with_the_details() {
        let info = info_wire("Atlas".into(), true, true);
        assert!(info.demo && info.version.is_some_and(|v| v.contains('.')));
        assert_eq!(info.project.project_name, "Atlas");
        let public = info_wire("Atlas".into(), false, false);
        assert!(!public.demo && public.project.project_name == "Atlas");
        assert_eq!(
            (public.version, public.storage, public.cache),
            (None, None, None)
        );
    }

    #[test]
    fn health_says_when_redis_is_down() {
        let h = health_json(&Health {
            postgres: true,
            redis: false,
        });
        assert_eq!(h["checks"]["redis"], "down (reads go to Postgres)");
        assert_eq!(h["status"], "ok");
    }
}
