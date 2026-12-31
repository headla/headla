//! Sign-in providers (issue #127): Google, Microsoft, GitHub and any OpenID Connect provider, as sign-in methods of one account
//! (`headla_identities`). OpenID Connect Core 1.0 and Discovery 1.0; OAuth 2.0 (RFC 6749) for GitHub; RFC 9700: the authorization
//! code flow only, PKCE with `S256` on every flow, the exact redirect address, `state` and `nonce` checked, no implicit flow.
//!
//! The kinds are registry entries (`auth/methods/<id>.rs`, each with a [`Preset`]); what they share is here: the settings an
//! administrator gives them (`ProviderConfig`, the secret sealed with the keyring), the flow of a redirect (`flow`), the OpenID
//! (`oidc`) and OAuth (`github`) conversations with a provider, and what a person may do with their linked providers (`account`).

mod account;
mod admin;
mod engine;
mod flow;
mod github;
mod http;
mod identity;
mod oidc;
mod pending;
mod pkce;
mod real;
mod settings;
mod signup;

pub use account::{Fresh, Methods};
pub use admin::{clean_domains, ProviderChange, ProviderView};
pub use engine::Finished;
pub use flow::{Begun, Intent, Params, FLOW_SECONDS};
pub use http::{Answer, NoHttp, ProviderHttp, MAX_BODY, TIMEOUT};
pub(crate) use identity::ProviderIdentity;
pub use pkce::{base64url, challenge};
pub use real::NetHttp;
pub(crate) use settings::{Providers, SECRET_PURPOSE};

use std::fmt;

/// How a provider is talked to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// OpenID Connect: discovery, the ID token and its signature.
    Oidc,
    /// OAuth 2.0 without an ID token (GitHub): the person is read from the API with the access token.
    GitHub,
}

/// What a provider kind brings: its own address (empty: the administrator must give one), what it asks for, how it is talked to.
#[derive(Debug, Clone, Copy)]
pub struct Preset {
    pub kind: Kind,
    /// The issuer (OpenID) or the base address of the OAuth endpoints (GitHub); an administrator may set another one.
    pub issuer: &'static str,
    /// The hosts beside the one of `issuer` that a sign-in at that address calls (`docs/connections.md` lists them for the operator).
    pub further_hosts: &'static [&'static str],
    pub scope: &'static str,
    /// The issuer in an ID token is not the one of the discovery document but one per tenant (Microsoft's `common`).
    pub tenant_issuers: bool,
}

/// A provider as the methods read it: what the administrator set, with the secret opened.
#[derive(Clone, PartialEq, Eq, Default)]
pub struct ProviderConfig {
    pub id: String,
    pub enabled: bool,
    pub client_id: String,
    pub client_secret: Option<String>,
    /// What the administrator set; empty means the preset's own address.
    pub issuer: String,
    pub signup_enabled: bool,
    pub signup_role: String,
    pub allowed_domains: Vec<String>,
    pub trust_mfa: bool,
    /// The address the provider sends the person back to: `{public address}/auth/{id}/callback`.
    pub redirect_uri: String,
}

impl fmt::Debug for ProviderConfig {
    /// The client secret is left out: `{:?}` in a log line or a panic message must not write it.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ProviderConfig")
            .field("id", &self.id)
            .field("enabled", &self.enabled)
            .finish_non_exhaustive()
    }
}

impl ProviderConfig {
    /// The issuer to use: the administrator's, else the preset's.
    pub fn issuer_or<'a>(&'a self, preset: &'a Preset) -> &'a str {
        let own = self.issuer.trim().trim_end_matches('/');
        if own.is_empty() {
            preset.issuer.trim_end_matches('/')
        } else {
            own
        }
    }
}

/// Why a sign-in with a provider did not finish. Only the log sees the reason; the person is told one thing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Fail(pub &'static str);

#[cfg(test)]
mod account_tests;
#[cfg(test)]
mod admin_tests;
#[cfg(test)]
mod method_notice_tests;
#[cfg(test)]
mod oidc_tests;
#[cfg(test)]
mod signup_name_tests;
#[cfg(test)]
mod signup_tests;
#[cfg(test)]
mod support_tests;
