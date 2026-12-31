//! The `oidc` sign-in method: OpenID Connect as a provider of the redirect flow (`auth/providers`). It is a kind: a preset (its address,
//! what it asks for); the settings an administrator gives it, and everything about the flow, are shared.

use super::RedirectMethod;
use crate::auth::providers::{Kind, Preset};
use headla_core::presentation::Meta;

/// OpenID Connect.
pub static ENTRY: RedirectMethod = RedirectMethod::new(
    ("oidc", 50),
    Meta {
        label: "OpenID Connect",
        description: "Sign in with an OpenID Connect provider.",
        icon: "log-in",
    },
    Preset { kind: Kind::Oidc, issuer: "", further_hosts: &[], scope: "openid email profile", tenant_issuers: false },
);
