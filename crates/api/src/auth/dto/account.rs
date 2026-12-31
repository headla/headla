//! Bodies and answers of the account-security endpoints: changing a password, the list of
//! sessions and two-factor sign-in.

use crate::http::reply::Reply;
use headla_services::{Changed, Enrollment, SessionInfo, TwoFactorStatus};
use headla_wire::auth as wire;
use serde_json::Value;

/// The password and code alone: ending sessions, turning two-factor off and an administrator's reset end what they end in any
/// case, so their body offers no `end_other_sessions` (#889); only new recovery codes ([`CodesBody`]) act on it. A field an older
/// client still sends is read past.
pub use headla_wire::auth::Proof as ProofBody;
pub use headla_wire::auth_body::{
    ChangeEmail as EmailChangeBody, ChangePassword as ChangePasswordBody,
    ConfirmEmail as ConfirmEmailBody, EnableTwoFactor as CodeBody, Reauth as CodesBody,
};

/// The new access token after a password change (the new refresh token travels apart).
pub fn changed_json(c: &Changed) -> Value {
    let token = wire::AccessToken {
        access_token: c.access_token.clone(),
        expires: c.expires,
        refresh_token: None,
    };
    serde_json::to_value(token).unwrap_or(Value::Null)
}

/// One session in a list.
pub fn session_json(s: &SessionInfo) -> Value {
    let wire = headla_wire::auth::Session {
        id: s.id.clone(),
        device: s.device.clone(),
        ip_address: s.ip_address.clone(),
        created: s.created.clone(),
        last_active: s.last_active.clone(),
        current: s.current,
    };
    serde_json::to_value(wire).unwrap_or(Value::Null)
}

/// What the setup page shows: the key to type, the link and the QR code (an SVG).
pub fn enrollment_json(e: &Enrollment) -> Value {
    let shape = wire::Enrollment {
        secret: e.secret.clone(),
        uri: e.uri.clone(),
        qr_svg: e.qr_svg.clone(),
    };
    serde_json::to_value(shape).unwrap_or(Value::Null)
}

/// Where a person stands with two-factor sign-in.
pub fn status_json(s: &TwoFactorStatus) -> Value {
    let shape = wire::TwoFactorStatus {
        enabled: s.enabled,
        required: s.required,
        recovery_codes_left: u32::try_from(s.codes_left).unwrap_or(u32::MAX),
    };
    serde_json::to_value(shape).unwrap_or(Value::Null)
}

/// The recovery codes, shown once (no refresh token: it is added when the client has no cookie).
pub fn codes_json(codes: &[String]) -> Value {
    let shape = wire::RecoveryCodes {
        recovery_codes: codes.to_vec(),
        refresh_token: None,
    };
    serde_json::to_value(shape).unwrap_or(Value::Null)
}

/// The password and code a person gave to prove who they are, as the services take them.
pub fn proof_of(b: &ProofBody) -> headla_services::Proof<'_> {
    headla_services::Proof {
        password: &b.password,
        code: &b.code,
    }
}

/// End every session of `user` and answer as `ended_reply` says.
pub async fn end_all_of(
    s: &crate::http::state::AppState,
    (acc, user): (&headla_core::Caller, &str),
    (b, ask): (&ProofBody, &std::collections::HashMap<String, String>),
) -> crate::http::error::ApiResult<Reply> {
    let ended = s
        .services
        .sessions
        .end_all(user, (acc, proof_of(b)))
        .await?;
    Ok(ended_reply(ask, ended))
}

/// The answer of ending every session: `204` with no body, or, when the request asks `?return=count`, `200` with how many ended
/// (`{"data": {"ended": 2}}`), so a page can say what the server did and not what it had listed.
pub fn ended_reply(ask: &std::collections::HashMap<String, String>, ended: u64) -> Reply {
    if ask.get("return").map(String::as_str) == Some("count") {
        Reply::data(serde_json::json!({ "ended": ended }))
    } else {
        Reply::NoContent
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bodies_read_with_missing_fields() {
        let change: ChangePasswordBody = serde_json::from_str("{}").unwrap_or_default();
        assert_eq!(
            (
                change.current_password.as_str(),
                change.new_password.as_str()
            ),
            ("", "")
        );
        let proof: ProofBody = serde_json::from_str(r#"{"password": "x"}"#).unwrap_or_default();
        assert_eq!((proof.password.as_str(), proof.code.as_str()), ("x", ""));
        // An older client still sends `end_other_sessions` with a proof (#889): the body reads, the field changes nothing.
        let old: Result<ProofBody, _> =
            serde_json::from_str(r#"{"password": "x", "end_other_sessions": true}"#);
        assert!(old.is_ok_and(|b| b.password == "x"));
        // The API document says so: only new recovery codes name the body with the field.
        let doc =
            serde_json::to_value(<crate::http::openapi::ApiDoc as utoipa::OpenApi>::openapi());
        let body = |m: &str, p: &str| {
            let at = &doc
                .as_ref()
                .ok()
                .map(|d| d["paths"][p][m].clone())
                .unwrap_or_default();
            at["requestBody"]["content"]["application/json"]["schema"]["$ref"].clone()
        };
        let proofs = ["/auth/sessions", "/auth/sessions/{id}", "/users/{id}/2fa"];
        let more = ["/users/{id}/sessions", "/users/{id}/sessions/{session}"];
        for p in proofs.into_iter().chain(more) {
            assert_eq!(body("delete", p), "#/components/schemas/Proof", "{p}");
        }
        assert_eq!(
            body("post", "/auth/2fa/disable"),
            "#/components/schemas/Proof"
        );
        assert_eq!(
            body("post", "/auth/2fa/codes"),
            "#/components/schemas/Reauth"
        );
    }

    #[test]
    fn a_session_shows_no_token_or_digest() {
        let s = SessionInfo {
            id: "s1".into(),
            device: "Firefox on Linux".into(),
            ip_address: Some("10.0.0.1".into()),
            created: "2026-11-25T10:00:00Z".into(),
            last_active: "2026-11-25T10:05:00Z".into(),
            current: true,
        };
        let j = session_json(&s);
        let keys: Vec<&str> = j
            .as_object()
            .map(|o| o.keys().map(String::as_str).collect())
            .unwrap_or_default();
        assert_eq!(keys.len(), 6);
        assert!(!j.to_string().contains("token"));
    }

    #[test]
    fn the_status_names_what_the_page_needs() {
        let j = status_json(&TwoFactorStatus {
            enabled: true,
            required: false,
            codes_left: 7,
        });
        assert_eq!(j["recovery_codes_left"], 7);
    }

    #[test]
    fn proof_of_hands_over_the_password_and_code_of_the_request() {
        // Closest test: `bodies_read_with_missing_fields` reads a body but never calls `proof_of`.
        let body: ProofBody =
            serde_json::from_str(r#"{"password": "pw-1", "code": "123456"}"#).unwrap_or_default();
        let proof = proof_of(&body);
        assert_eq!((proof.password, proof.code), ("pw-1", "123456"));
    }

    #[test]
    fn ended_reply_counts_only_when_the_request_asks_for_the_count() {
        // Closest test: none covers `ended_reply`; the API tests only go through the endpoint.
        let ask = |v: Option<&str>| {
            let mut m = std::collections::HashMap::new();
            if let Some(v) = v {
                m.insert("return".to_string(), v.to_string());
            }
            m
        };
        match ended_reply(&ask(Some("count")), 2) {
            Reply::Data(d) => assert_eq!(d, serde_json::json!({ "ended": 2 })),
            _ => panic!("expected the count"),
        }
        assert!(matches!(
            ended_reply(&ask(Some("other")), 2),
            Reply::NoContent
        ));
        assert!(matches!(ended_reply(&ask(None), 2), Reply::NoContent));
    }
}
