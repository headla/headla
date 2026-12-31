//! The `recovery_code` second factor: one of the recovery codes made when two-factor sign-in was turned on, each
//! good once, ever.

use super::SecondFactor;
use crate::auth::twofactor::{code_matches, Verifier};
use async_trait::async_trait;
use headla_core::presentation::Meta;
use headla_core::{ApiResult, Entry, User};

/// The recovery code.
#[derive(Debug)]
pub struct RecoveryCode;

pub static ENTRY: RecoveryCode = RecoveryCode;

impl Entry for RecoveryCode {
    fn id(&self) -> &'static str {
        "recovery_code"
    }

    fn order(&self) -> u16 {
        20
    }
}

#[async_trait]
impl SecondFactor for RecoveryCode {
    fn meta(&self) -> Meta {
        Meta {
            label: "Recovery code",
            description: "One of the codes kept for the day the authenticator app is lost; each works once.",
            icon: "key-round",
        }
    }

    /// Anything that is not an authenticator code: this factor comes last.
    fn recognises(&self, _typed: &str) -> bool {
        true
    }

    async fn find(&self, verifier: &Verifier, user: &User, typed: &str) -> ApiResult<Option<i64>> {
        for c in verifier.repository().unused_codes(&user.id).await? {
            if code_matches(&c.code_hash, typed).await? {
                return Ok(Some(c.id));
            }
        }
        Ok(None)
    }

    async fn use_up(&self, verifier: &Verifier, _user: &User, found: i64) -> ApiResult<bool> {
        verifier.repository().use_code(found).await
    }
}
