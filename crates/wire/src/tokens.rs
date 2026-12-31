//! The shapes of `/tokens` (API tokens for apps and scripts) and of `/setup` (the first run of a project).

use serde::{Deserialize, Serialize};

/// One API token, as `GET /tokens` lists it. The `secret` is in the answer that makes the token, once, and never in a list.
#[derive(Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ApiToken {
    pub id: String,
    pub name: String,
    /// The role whose grants the requests of the token run under.
    pub role: String,
    /// The first characters of the secret, to tell tokens apart.
    pub prefix: String,
    pub created: String,
    /// The moment the token ends, in UTC; at that moment it is already over (none: never).
    #[cfg_attr(feature = "openapi", schema(format = DateTime))]
    pub expires: Option<String>,
    pub last_used: Option<String>,
    /// `active`, `expired` or `revoked`.
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub secret: Option<String>,
}

impl std::fmt::Debug for ApiToken {
    /// The secret is left out: `{:?}` in a log line or a panic message must not write it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ApiToken")
            .field("id", &self.id)
            .field("name", &self.name)
            .field("role", &self.role)
            .field("status", &self.status)
            .field("secret", &self.secret.as_ref().map(|_| "[redacted]"))
            .finish_non_exhaustive()
    }
}

/// `POST /tokens`.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct NewToken {
    pub name: String,
    pub role: String,
    /// The moment the token ends: an RFC 3339 time with seconds and an offset (`2027-12-31T23:59:59+06:30`, or `Z` for UTC), in the
    /// future. A plain day is refused. Left out or empty: never.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires: Option<String>,
}

/// `GET /setup`: whether the project still has no superuser, and the shortest password it will accept.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SetupStatus {
    pub needed: bool,
    pub password_min_length: u32,
}

/// `POST /setup`: the project's name and its first superuser.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct NewSetup {
    pub project_name: String,
    pub email: String,
    pub password: String,
    /// Check new passwords against known leaks (`check_breached_passwords`); left out means off.
    pub check_breached_passwords: Option<bool>,
}

impl std::fmt::Debug for NewSetup {
    /// The password is left out: `{:?}` in a log line or a panic message must not write it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewSetup")
            .field("project_name", &self.project_name)
            .field("email", &self.email)
            .field("password", &"[redacted]")
            .field("check_breached_passwords", &self.check_breached_passwords)
            .finish()
    }
}

/// The answer of `POST /setup`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SetupDone {
    pub done: bool,
}

crate::json_read!(ApiToken {
    id,
    name,
    role,
    prefix,
    created,
    expires: default,
    last_used: default,
    status,
    secret: default
});

crate::json_read!(SetupStatus {
    needed: default,
    password_min_length: default
});

crate::json_read!(SetupDone { done });
#[cfg(test)]
mod tests {
    use super::*;

    const LISTED: &str = r#"{"id":"t1","name":"CI","role":"reader","prefix":"hla_ab12","created":"2026-11-25T10:00:00Z","expires":null,"last_used":null,"status":"active"}"#;
    const MADE: &str = r#"{"id":"t1","name":"CI","role":"reader","prefix":"hla_ab12","created":"2026-11-25T10:00:00Z","expires":"2027-01-01T17:29:59Z","last_used":null,"status":"active","secret":"hla_ab12cdef"}"#;

    #[test]
    fn a_listed_token_has_no_secret_and_a_new_one_has_it_once() {
        let listed: ApiToken = serde_json::from_str(LISTED).unwrap();
        assert!(listed.secret.is_none());
        assert_eq!(serde_json::to_string(&listed).unwrap(), LISTED);
        let made: ApiToken = serde_json::from_str(MADE).unwrap();
        assert_eq!(made.secret.as_deref(), Some("hla_ab12cdef"));
        assert_eq!(serde_json::to_string(&made).unwrap(), MADE);
        assert!(!format!("{made:?}").contains("cdef"));
    }

    #[test]
    fn the_bodies_and_answers_of_tokens_and_setup_are_read_as_recorded() {
        let never = NewToken {
            name: "CI".into(),
            role: "reader".into(),
            expires: None,
        };
        assert_eq!(
            serde_json::to_string(&never).unwrap(),
            r#"{"name":"CI","role":"reader"}"#
        );
        let status: SetupStatus =
            serde_json::from_str(r#"{"needed":true,"password_min_length":15}"#).unwrap();
        assert!(status.needed && status.password_min_length == 15);
        let setup: NewSetup = serde_json::from_str(
            r#"{"project_name":"Atlas","email":"a@b.c","password":"hunter2hunter2"}"#,
        )
        .unwrap();
        let shown = format!("{setup:?}");
        assert!(!shown.contains("hunter2"));
        assert!(
            shown.contains("NewSetup") && shown.contains("[redacted]") && shown.contains("Atlas")
        );
        assert_eq!(setup.check_breached_passwords, None, "left out means off");
        let done: SetupDone = serde_json::from_str(r#"{"done":true}"#).unwrap();
        assert!(done.done);
    }
}
