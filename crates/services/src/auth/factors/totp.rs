//! The `totp` second factor: the 6-digit code of an authenticator app, accepted once for its 30-second step.

use super::SecondFactor;
use crate::auth::twofactor::{looks_like_totp, Verifier};
use async_trait::async_trait;
use headla_core::presentation::Meta;
use headla_core::{ApiResult, Entry, User};

/// The authenticator code.
#[derive(Debug)]
pub struct Totp;

pub static ENTRY: Totp = Totp;

impl Entry for Totp {
    fn id(&self) -> &'static str {
        "totp"
    }

    fn order(&self) -> u16 {
        10
    }
}

#[async_trait]
impl SecondFactor for Totp {
    fn meta(&self) -> Meta {
        Meta {
            label: "Authenticator app",
            description: "A 6-digit code from an authenticator app, once for each 30 seconds.",
            icon: "smartphone",
        }
    }

    fn recognises(&self, typed: &str) -> bool {
        looks_like_totp(typed)
    }

    async fn find(&self, verifier: &Verifier, user: &User, typed: &str) -> ApiResult<Option<i64>> {
        Ok(verifier.totp_step(user, typed))
    }

    async fn use_up(&self, verifier: &Verifier, user: &User, found: i64) -> ApiResult<bool> {
        verifier.repository().use_step(&user.id, found).await
    }
}
