//! The `google` sign-in method: Google as a provider of the redirect flow (`auth/providers`). It is a kind: a preset (its address,
//! what it asks for); the settings an administrator gives it, and everything about the flow, are shared.

use super::RedirectMethod;
use crate::auth::providers::{Kind, Preset};
use headla_core::presentation::Meta;

/// Google.
pub static ENTRY: RedirectMethod = RedirectMethod::new(
    ("google", 20),
    Meta {
        label: "Google",
        description: "Sign in with your Google account.",
        icon: "log-in",
    },
    Preset { kind: Kind::Oidc, issuer: "https://accounts.google.com", further_hosts: &["oauth2.googleapis.com", "www.googleapis.com"], scope: "openid email profile", tenant_issuers: false },
);
