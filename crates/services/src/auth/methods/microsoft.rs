//! The `microsoft` sign-in method: Microsoft as a provider of the redirect flow (`auth/providers`). It is a kind: a preset (its address,
//! what it asks for); the settings an administrator gives it, and everything about the flow, are shared.

use super::RedirectMethod;
use crate::auth::providers::{Kind, Preset};
use headla_core::presentation::Meta;

/// Microsoft.
pub static ENTRY: RedirectMethod = RedirectMethod::new(
    ("microsoft", 30),
    Meta {
        label: "Microsoft",
        description: "Sign in with your Microsoft account.",
        icon: "log-in",
    },
    Preset { kind: Kind::Oidc, issuer: "https://login.microsoftonline.com/common/v2.0", further_hosts: &[], scope: "openid email profile", tenant_issuers: true },
);
