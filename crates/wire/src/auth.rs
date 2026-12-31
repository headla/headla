//! The shapes of the sign-in domain (`/auth`, and the sessions of `/users/{id}/sessions`).

use serde::{Deserialize, Serialize};

/// One session of a person, as `GET /auth/sessions` and `GET /users/{id}/sessions` show it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Session {
    pub id: String,
    /// What the browser said it was: `Firefox on Linux`.
    pub device: String,
    pub ip_address: Option<String>,
    pub created: String,
    pub last_active: String,
    /// The session of the request that asked for the list.
    pub current: bool,
}

/// The answer of ending every session of a person: how many the server ended.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SessionsEnded {
    pub ended: u64,
}

/// The value of `session` in the answer of a saved change of the caller's own roles or password, or of the delete of a role
/// they hold, when renewing their session failed (#748): the change is saved, the session has ended and they sign in again.
pub const SESSION_ENDED: &str = "ended";

/// The member of the problem answered by a change that is saved but whose later step failed (the policy rebuild after a role
/// delete, #786): `true`, so a client knows the change stands and does not send it again.
pub const SAVED_MEMBER: &str = "saved";

/// The tokens a sign-in, a refresh or a password change answers with. A client that keeps its refresh token in a cookie does not get
/// it in the answer.
#[derive(Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AccessToken {
    pub access_token: String,
    /// Seconds until it ends.
    pub expires: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
}

impl std::fmt::Debug for AccessToken {
    /// Names the type only: it holds tokens.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AccessToken").finish_non_exhaustive()
    }
}

/// What a re-authentication gives back besides its own answer: the new refresh token, for a client that has no cookie.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Rotated {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
}

/// A sign-in method, as `GET /auth/methods` lists it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Method {
    pub id: String,
    pub label: String,
    pub description: String,
    pub icon: String,
    /// `credentials`, `redirect`, `challenge` or `email_link`.
    pub flow: String,
}

/// The one answer a request that must not tell whether an account exists gives.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Message {
    pub message: String,
}

/// The answer of a request to change the email address: the address the link was sent to.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct PendingEmail {
    pub pending_email: String,
}

/// The answer of the use of the link: the new address.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct EmailChanged {
    pub email: String,
}

/// Where a person stands with two-factor sign-in.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct TwoFactorStatus {
    pub enabled: bool,
    /// A role of theirs requires it.
    pub required: bool,
    pub recovery_codes_left: u32,
}

/// What a person scans to set up two-factor sign-in: the secret, its `otpauth` link and the QR code (SVG).
#[derive(Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Enrollment {
    pub secret: String,
    pub uri: String,
    pub qr_svg: String,
}

impl std::fmt::Debug for Enrollment {
    /// Names the type only: it holds the secret.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Enrollment").finish_non_exhaustive()
    }
}

/// The recovery codes (shown once), with the new refresh token for a client that has no cookie.
#[derive(Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RecoveryCodes {
    pub recovery_codes: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refresh_token: Option<String>,
}

impl std::fmt::Debug for RecoveryCodes {
    /// Names the type only: it holds the codes.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RecoveryCodes").finish_non_exhaustive()
    }
}

/// The proof of who is asking, for ending sessions: the password and, with two-factor sign-in, a code.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Proof {
    #[serde(default)]
    pub password: String,
    #[serde(default)]
    pub code: String,
}

impl std::fmt::Debug for Proof {
    /// Names the type only: it holds a password and a code.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Proof").finish_non_exhaustive()
    }
}

crate::json_read!(Session {
    id,
    device: default,
    ip_address: default,
    created,
    last_active,
    current: default
});

crate::json_read!(AccessToken {
    access_token,
    expires: default,
    refresh_token: default
});

crate::json_read!(Method {
    id,
    label: default,
    description: default,
    icon: default,
    flow: default
});

crate::json_read!(Message { message });

crate::json_read!(SessionsEnded { ended });

crate::json_read!(PendingEmail { pending_email });

crate::json_read!(EmailChanged { email });

crate::json_read!(TwoFactorStatus {
    enabled,
    required,
    recovery_codes_left
});

crate::json_read!(Enrollment {
    secret,
    uri,
    qr_svg
});

crate::json_read!(RecoveryCodes {
    recovery_codes,
    refresh_token: default
});
/// `POST /auth/{method}/enrol`: the method is set up for the signed-in person.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Enrolled {
    pub enrolled: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    const SESSION: &str = r#"{"id":"s1","device":"Firefox on Linux","ip_address":"203.0.113.7","created":"2026-11-26T09:00:00+00:00","last_active":"2026-11-26T10:00:00+00:00","current":true}"#;

    #[test]
    fn a_session_is_read_and_written_as_the_server_wrote_it() {
        let s: Session = serde_json::from_str(SESSION).unwrap();
        assert!(s.current && s.ip_address.as_deref() == Some("203.0.113.7"));
        assert_eq!(serde_json::to_string(&s).unwrap(), SESSION);
        let bare: Session =
            serde_json::from_str(r#"{"id":"s","created":"a","last_active":"b","ip_address":null}"#)
                .unwrap();
        assert!(bare.ip_address.is_none() && !bare.current && bare.device.is_empty());
    }

    #[test]
    fn the_answers_of_sign_in_methods_and_the_account_are_read_as_recorded() {
        let token: AccessToken =
            serde_json::from_str(r#"{"access_token":"a.b.c","expires":900}"#).unwrap();
        assert!(token.refresh_token.is_none());
        assert_eq!(
            serde_json::to_string(&token).unwrap(),
            r#"{"access_token":"a.b.c","expires":900}"#
        );
        assert!(!format!("{token:?}").contains("a.b.c"));
        let scripts: AccessToken =
            serde_json::from_str(r#"{"access_token":"a","expires":1,"refresh_token":"r"}"#)
                .unwrap();
        assert_eq!(scripts.refresh_token.as_deref(), Some("r"));
        let method: Method = serde_json::from_str(r#"{"id":"password","label":"Password","description":"An email address and a password.","icon":"key-round","flow":"credentials"}"#).unwrap();
        assert_eq!(method.flow, "credentials");
        let status: TwoFactorStatus =
            serde_json::from_str(r#"{"enabled":true,"required":false,"recovery_codes_left":7}"#)
                .unwrap();
        assert!(status.enabled && status.recovery_codes_left == 7);
        let codes: RecoveryCodes =
            serde_json::from_str(r#"{"recovery_codes":["abcd-ef01-2345"]}"#).unwrap();
        assert_eq!(codes.recovery_codes.len(), 1);
        assert!(!format!("{codes:?}").contains("abcd"));
        let e: Enrollment =
            serde_json::from_str(r#"{"secret":"JBSW","uri":"otpauth://x","qr_svg":"<svg/>"}"#)
                .unwrap();
        assert!(!format!("{e:?}").contains("JBSW"));
    }

    #[test]
    fn the_messages_and_the_pending_address_are_read_as_recorded() {
        let m: Message = serde_json::from_str(
            r#"{"message":"If that address has an account, a link is on its way."}"#,
        )
        .unwrap();
        assert!(m.message.starts_with("If that"));
        let p: PendingEmail =
            serde_json::from_str(r#"{"pending_email":"new@example.com"}"#).unwrap();
        assert_eq!(p.pending_email, "new@example.com");
        let c: EmailChanged = serde_json::from_str(r#"{"email":"new@example.com"}"#).unwrap();
        assert_eq!(c.email, "new@example.com");
        assert_eq!(serde_json::to_string(&Rotated::default()).unwrap(), "{}");
        let n: SessionsEnded = serde_json::from_str(r#"{"ended":2}"#).unwrap();
        assert_eq!(n.ended, 2);
    }

    #[test]
    fn a_proof_is_never_printed() {
        let p = Proof {
            password: "hunter2hunter2".into(),
            code: "123456".into(),
        };
        assert!(!format!("{p:?}").contains("hunter2"));
        assert_eq!(
            serde_json::to_string(&p).unwrap(),
            r#"{"password":"hunter2hunter2","code":"123456"}"#
        );
    }
}
