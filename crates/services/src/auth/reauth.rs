//! Authenticating again before a sensitive change (OWASP Authentication Cheat Sheet, "Require
//! Re-authentication for Sensitive Features"; OWASP ASVS 5.0.0 V7.5.1, V7.5.2): changing the
//! email address, or ending sessions. A valid session is not enough: the person proves who they
//! are again with their password, or a code of their second factor.
//!
//! Wrong answers count against the rate limit like wrong passwords at sign-in (scope `reauth`,
//! through `Limiter::attempt`), so a stolen session cannot be used to guess the password. A right
//! answer clears the person's count; the address keeps its own.

use crate::auth::twofactor::Verifier;
use crate::auth::{address, verify_password, Limiter, Verdict};
use crate::users::account_of;
use headla_core::*;
use headla_db::UserRepository;
use std::sync::Arc;

/// The counters of re-authentication attempts (the self-test lifts the locks it reaches there, issues #729 and #733).
pub const SCOPE: &str = "reauth";

/// What the person gave to prove who they are (an empty text is "not given").
#[derive(Clone, Copy, Default)]
pub struct Proof<'a> {
    pub password: &'a str,
    /// An authenticator code or a recovery code.
    pub code: &'a str,
}

impl<'a> std::fmt::Debug for Proof<'a> {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Proof")
            .field("password", &"[redacted]")
            .field("code", &"[redacted]")
            .finish()
    }
}

/// What a change asks for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Need {
    /// The password, and a code too when two-factor sign-in is on (changing the email).
    PasswordAndCode,
    /// The password, or a code when two-factor sign-in is on (ending sessions).
    PasswordOrCode,
}

pub struct Reauth {
    users: Arc<dyn UserRepository>,
    verifier: Arc<Verifier>,
    limiter: Arc<Limiter>,
}

crate::opaque_debug!(Reauth);

/// A refused answer, naming the field that is wrong.
fn wrong(field: &str, message: &str) -> ApiResult<Verdict> {
    Ok(Verdict::Wrong(ApiError::field(field, message)))
}

impl Reauth {
    pub fn new(
        users: Arc<dyn UserRepository>,
        verifier: Arc<Verifier>,
        limiter: Arc<Limiter>,
    ) -> Reauth {
        Reauth {
            users,
            verifier,
            limiter,
        }
    }

    /// The signed-in person, once they proved who they are as `need` says; or the error that
    /// names what is wrong (`password` or `code`).
    pub async fn confirm(&self, acc: &Caller, proof: Proof<'_>, need: Need) -> ApiResult<User> {
        let id = acc.user.as_deref().ok_or_else(ApiError::forbidden)?;
        // The person is read inside the proof, so a locked caller costs no database read (#752).
        let check = async {
            let user = account_of(&*self.users, id)
                .await?
                .ok_or_else(ApiError::forbidden)?;
            Ok(match self.prove(&user, proof, need).await? {
                Verdict::Right(()) => Verdict::Right(user),
                Verdict::Wrong(e) => Verdict::Wrong(e),
            })
        };
        self.limiter.attempt(SCOPE, address(acc), id, check).await
    }

    /// Whether `proof` is enough for `need`. A fault of the code check is an `Err`, not a wrong answer.
    async fn prove(&self, user: &User, proof: Proof<'_>, need: Need) -> ApiResult<Verdict> {
        let password_ok = verify_password(proof.password, &user.password_hash);
        match need {
            Need::PasswordAndCode => {
                if proof.password.is_empty() || !password_ok.await? {
                    return wrong("password", "That is not your password.");
                }
                if user.totp_enabled && !self.code_ok(user, proof.code).await? {
                    return wrong("code", "Enter a right code from your authenticator app.");
                }
                Ok(Verdict::Right(()))
            }
            Need::PasswordOrCode if !proof.password.is_empty() => {
                if password_ok.await? {
                    Ok(Verdict::Right(()))
                } else {
                    wrong("password", "That is not your password.")
                }
            }
            Need::PasswordOrCode if user.totp_enabled && !proof.code.trim().is_empty() => {
                if self.code_ok(user, proof.code).await? {
                    Ok(Verdict::Right(()))
                } else {
                    wrong("code", "That code is not right.")
                }
            }
            Need::PasswordOrCode => wrong(
                "password",
                "Enter your password (or a code from your authenticator app) to continue.",
            ),
        }
    }

    async fn code_ok(&self, user: &User, code: &str) -> ApiResult<bool> {
        self.verifier.accept(user, code.trim()).await
    }
}

#[cfg(test)]
#[path = "reauth_tests.rs"]
mod tests;
