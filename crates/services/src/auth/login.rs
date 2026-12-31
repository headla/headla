//! Signing in with a password, then the second factor when the account has one: the request, and `sign_in`, which
//! hands it to the password method and the engine (`auth/engine.rs`).
//!
//! A wrong email or password answers `INVALID_CREDENTIALS` and tells nothing else. Only a
//! person who knows the password learns that a code is needed (`SECOND_FACTOR_REQUIRED`, which does
//! not count as a failure); a wrong code counts like a wrong password.
//!
//! Every sign-in by a method that starts with credentials goes through [`AuthService::sign_in_by`], which takes one attempt
//! for the address and the email before the proof (issue #749: counted and checked in one step, so a burst of sign-ins gets
//! no more tries than the same sign-ins one after another).
//!
//! The cost of that order, accepted (issue #831): the attempt that reaches the email's free number sets the lock when it is
//! taken, before its password is checked. So while a burst of wrong passwords for one email is still being checked, the
//! owner's right password, and a right second-factor code, get "too many attempts" too. The lock lifts when those attempts
//! are given back (a right answer, a fault), or ends on time when they are kept as failures. Checking the password first
//! would let the whole burst through the lock, which is what #749 closed.

use super::engine::Extras;
use super::limiter::SIGN_IN;
use super::methods::AuthMethod;
use super::session::Tokens;
use super::{AuthService, Counter, Origin};
use headla_core::*;
use serde_json::{json, Value};
use std::sync::atomic::{AtomicBool, Ordering};

/// What a person gives to sign in.
pub struct SignInRequest<'a> {
    pub email: &'a str,
    pub password: &'a str,
    /// The authenticator or recovery code, needed when the account has two-factor sign-in on.
    pub otp: Option<&'a str>,
    /// "Keep me signed in": the long absolute timeout and a persistent cookie.
    pub remember: bool,
}

impl<'a> std::fmt::Debug for SignInRequest<'a> {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SignInRequest")
            .field("email", &self.email)
            .field("password", &"[redacted]")
            .field("otp", &self.otp.as_ref().map(|_| "[redacted]"))
            .field("remember", &self.remember)
            .finish()
    }
}

/// Whether a rejection kept the attempts a sign-in took (issue #749), so they count as its failure.
#[derive(Debug, Default)]
pub(super) struct Kept(AtomicBool);

impl Kept {
    /// A rejection keeps the attempts.
    pub(super) fn keep(&self) {
        self.0.store(true, Ordering::SeqCst);
    }
}

impl AuthService {
    /// Sign in with `method` and what the person gave it. Before the proof, one attempt is taken for the address and the
    /// email (issue #749); a rejection keeps both as failures ([`Limiter::keep`](super::Limiter::keep)), a success gives back the address's (the email's is cleared),
    /// and anything else gives both back.
    pub(super) async fn sign_in_by(
        &self,
        method: &'static dyn AuthMethod,
        input: &Value,
        extras: Extras<'_>,
        from: Origin,
    ) -> ApiResult<Tokens> {
        let who = method.who(input).unwrap_or_default();
        let ip = from.ip.clone().unwrap_or_else(|| "unknown".into());
        let counters = [
            Counter::address(SIGN_IN, &ip),
            Counter::person(SIGN_IN, &who),
        ];
        let taken = match self.limiter.flood(&ip) {
            Ok(()) => self.limiter.take_all(counters).await,
            Err(e) => Err(e),
        };
        let [address, email] = taken.inspect_err(|_| {
            tracing::warn!(ip = %ip, request = ?from.request, "sign-in refused: too many attempts");
        })?;
        let kept = Kept::default();
        let extras = Extras {
            kept: Some(&kept),
            ..extras
        };
        let answer = self
            .prove_and_finish(method, input, (&who, extras), from)
            .await;
        if answer.is_ok() {
            // The success cleared the email's counter (`issue_after_proof`): its attempt is disarmed, so no late give-back
            // lands on a wrong password counted after the clear (issue #831).
            self.limiter.give_back([address]).await;
            email.disarm();
        } else if kept.0.load(Ordering::SeqCst) {
            self.limiter.keep([address, email]).await;
        } else {
            self.limiter.give_back([address, email]).await;
        }
        answer
    }

    pub async fn login(&self, email: &str, password: &str, from: Origin) -> ApiResult<Tokens> {
        self.login_with(email, password, None, from).await
    }

    /// Sign in with an optional code, remembered (a session of the long absolute timeout).
    pub async fn login_with(
        &self,
        email: &str,
        password: &str,
        otp: Option<&str>,
        from: Origin,
    ) -> ApiResult<Tokens> {
        let request = SignInRequest {
            email,
            password,
            otp,
            remember: true,
        };
        self.sign_in(request, from).await
    }

    /// Sign in with the password method (`/auth/login`, the alias of `/auth/password/start`).
    pub async fn sign_in(&self, request: SignInRequest<'_>, from: Origin) -> ApiResult<Tokens> {
        let SignInRequest {
            email,
            password,
            otp,
            remember,
        } = request;
        let input = json!({ "email": email, "password": password });
        let extras = Extras {
            otp,
            remember,
            kept: None,
        };
        match self.method("password") {
            Some(method) => self.sign_in_by(method, &input, extras, from).await,
            None => Err(ApiError::invalid_credentials()),
        }
    }
}
