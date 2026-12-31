//! API token DTOs: a token as the API shows it (never with its digest) and the
//! body that makes one.

use headla_core::ApiToken;
use headla_wire::tokens as wire;
use serde_json::Value;

/// The token as listed. `secret` is given only once, when the token is made.
pub fn token_wire(t: &ApiToken, secret: Option<&str>) -> wire::ApiToken {
    wire::ApiToken {
        id: t.id.clone(),
        name: t.name.clone(),
        role: t.role.clone(),
        prefix: t.prefix.clone(),
        created: t.created.clone(),
        expires: t.expires.clone(),
        last_used: t.last_used.clone(),
        status: t.status.clone(),
        secret: secret.map(String::from),
    }
}

/// The token as listed, as JSON.
pub fn token_json(t: &ApiToken, secret: Option<&str>) -> Value {
    serde_json::to_value(token_wire(t, secret)).unwrap_or(Value::Null)
}

pub use headla_wire::tokens::NewToken as NewTokenBody;

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn token() -> ApiToken {
        ApiToken {
            id: "t1".into(),
            name: "CI".into(),
            role: "reader".into(),
            prefix: "hla_ab12".into(),
            created: "2026-11-25T10:00:00Z".into(),
            expires: None,
            last_used: None,
            status: "active".into(),
        }
    }

    #[test]
    fn the_secret_is_only_there_when_given() {
        assert!(token_json(&token(), None).get("secret").is_none());
        assert_eq!(token_json(&token(), Some("hla_x"))["secret"], "hla_x");
        let listed = token_json(&token(), None).to_string();
        assert!(!listed.contains("hash"), "{listed}");
    }

    #[test]
    fn a_body_may_leave_out_the_expiry() {
        let b: NewTokenBody =
            serde_json::from_value(json!({"name": "a", "role": "b"})).unwrap_or_default();
        assert_eq!(
            (b.name.as_str(), b.role.as_str(), b.expires),
            ("a", "b", None)
        );
    }
}
