//! The shapes of the sign-in providers (issue #127): where a flow sends the person, the ways an account signs in, what an administrator
//! sets for a provider, and the bodies that link, unlink, add a password, finish a sign-in that waits for a code and change a provider.
//! A body that holds a password, a code, a ticket or a secret never prints them.

use serde::{Deserialize, Serialize};

/// The `sign_in_error` of the address a provider's callback sends the browser to when the roles of the person do not let them use the
/// admin. Every other refusal is `refused`, and a sign-in that did not finish is `failed`.
pub const NO_ADMIN: &str = "no_admin";

/// The answer of `POST /auth/{provider}/start` and of the link and re-authentication starts: where to send the person.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Redirect {
    pub redirect: String,
}

/// One provider an account is linked to.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Linked {
    pub id: i64,
    pub provider: String,
    pub label: String,
    pub email: String,
    pub created: String,
}

/// The ways an account signs in: whether it has a password, and the providers it is linked to.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct SignInMethods {
    pub has_password: bool,
    pub providers: Vec<Linked>,
}

/// A provider as an administrator sees it. The client secret is never part of it: only whether one is saved.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ProviderSettings {
    pub id: String,
    pub label: String,
    /// `oidc` or `oauth`.
    pub kind: String,
    pub enabled: bool,
    pub client_id: String,
    pub secret_saved: bool,
    pub issuer: String,
    pub default_issuer: String,
    pub signup_enabled: bool,
    pub signup_role: String,
    pub allowed_domains: Vec<String>,
    pub trust_mfa: bool,
    /// The address to give the provider as the redirect address.
    pub redirect_uri: String,
}

crate::json_read!(Redirect { redirect });

crate::json_read!(Linked {
    id,
    provider,
    label: default,
    email: default,
    created: default
});

crate::json_read!(SignInMethods {
    has_password,
    providers: default
});

crate::json_read!(ProviderSettings {
    id,
    label: default,
    kind: default,
    enabled: default,
    client_id: default,
    secret_saved: default,
    issuer: default,
    default_issuer: default,
    signup_enabled: default,
    signup_role: default,
    allowed_domains: default,
    trust_mfa: default,
    redirect_uri: default
});

/// `POST /auth/{provider}/start`: whether the sign-in is kept after the browser closes (left out, it is).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Start {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub remember: Option<bool>,
}

/// What a person gives to prove who they are again: the password (or a code of the second factor), or the ticket a sign-in with a
/// provider gave.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Fresh {
    pub provider: String,
    pub password: String,
    pub code: String,
    pub ticket: String,
}

impl std::fmt::Debug for Fresh {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Fresh")
            .field("provider", &self.provider)
            .finish_non_exhaustive()
    }
}

/// `POST /auth/password/add`: the ticket of a sign-in with a provider and the password to add.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct AddPassword {
    pub ticket: String,
    pub password: String,
}

impl std::fmt::Debug for AddPassword {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AddPassword").finish_non_exhaustive()
    }
}

/// `POST /auth/pending`: the ticket of a provider sign-in that waits for the code of the second factor, and the code.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Pending {
    pub ticket: String,
    pub otp: String,
}

impl std::fmt::Debug for Pending {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Pending").finish_non_exhaustive()
    }
}

/// `PUT /auth/providers/{id}`: what changes; what is left out stays. The secret is written here and never read back.
#[derive(Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ProviderChange {
    pub enabled: Option<bool>,
    pub client_id: Option<String>,
    pub client_secret: Option<String>,
    pub issuer: Option<String>,
    pub signup_enabled: Option<bool>,
    pub signup_role: Option<String>,
    pub allowed_domains: Option<Vec<String>>,
    pub trust_mfa: Option<bool>,
}

impl std::fmt::Debug for ProviderChange {
    /// The secret is left out: `{:?}` in a log line or a panic message must not write it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("ProviderChange")
            .field("enabled", &self.enabled)
            .finish_non_exhaustive()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_body_never_prints_what_it_holds_secret() {
        let fresh = Fresh {
            password: "hunter2".into(),
            ticket: "tkt".into(),
            ..Fresh::default()
        };
        let change = ProviderChange {
            client_secret: Some("shh-secret".into()),
            ..ProviderChange::default()
        };
        let all = format!(
            "{fresh:?} {change:?} {:?} {:?}",
            AddPassword {
                ticket: "t".into(),
                password: "pw-secret".into()
            },
            Pending {
                ticket: "t".into(),
                otp: "123456".into()
            }
        );
        for secret in ["hunter2", "tkt", "shh-secret", "pw-secret", "123456"] {
            assert!(!all.contains(secret), "{secret} is printed");
        }
    }

    #[test]
    fn the_settings_of_a_provider_are_read_as_the_server_wrote_them() {
        let text = r#"{"id":"google","label":"Google","kind":"oidc","enabled":true,"client_id":"c","secret_saved":true,"issuer":"","default_issuer":"https://accounts.google.com","signup_enabled":false,"signup_role":"","allowed_domains":["example.com"],"trust_mfa":false,"redirect_uri":"https://h/auth/google/callback"}"#;
        let read: Result<ProviderSettings, _> = serde_json::from_str(text);
        let p = read.unwrap_or_default();
        assert_eq!(
            (p.id.as_str(), p.enabled, p.secret_saved),
            ("google", true, true)
        );
        assert_eq!(p.allowed_domains, vec!["example.com".to_string()]);
        assert_eq!(serde_json::to_string(&p).unwrap_or_default(), text);
    }
}
