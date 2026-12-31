//! The `github` sign-in method: GitHub as a provider of the redirect flow (`auth/providers`). It is a kind: a preset (its address,
//! what it asks for); the settings an administrator gives it, and everything about the flow, are shared.

use super::RedirectMethod;
use crate::auth::providers::{Kind, Preset};
use headla_core::presentation::Meta;

/// GitHub.
pub static ENTRY: RedirectMethod = RedirectMethod::new(
    ("github", 40),
    Meta {
        label: "GitHub",
        description: "Sign in with your GitHub account.",
        icon: "log-in",
    },
    Preset { kind: Kind::GitHub, issuer: "https://github.com", further_hosts: &["api.github.com"], scope: "read:user user:email", tenant_issuers: false },
);
