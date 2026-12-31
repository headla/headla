//! Checking a code a person typed: an authenticator code (once per 30-second step) or a
//! recovery code (once, ever). Shared by sign-in and by the two-factor settings.

use super::totp;
use crate::auth::factors::{self, SecondFactor};
use crate::shared::clock::{wall, Clock};
use headla_core::{ApiError, ApiResult, User};
use headla_db::TwoFactorRepository;
use headla_secrets::{SecretBox, SecretError};
use std::collections::HashSet;
use std::sync::{Arc, Mutex, PoisonError};

/// A right code of a person that is not used up yet ([`Verifier::find`]).
pub struct FoundCode {
    factor: &'static dyn SecondFactor,
    code: i64,
}

crate::opaque_debug!(FoundCode);

pub struct Verifier {
    repo: Arc<dyn TwoFactorRepository>,
    secrets: SecretBox,
    /// The time a code is judged at: the wall clock, or a test's own (issue #323).
    clock: Clock,
    /// The reasons a stored key could not be opened that the log already names.
    named: Mutex<HashSet<SecretError>>,
}

crate::opaque_debug!(Verifier);

impl Verifier {
    pub fn new(repo: Arc<dyn TwoFactorRepository>, secrets: SecretBox) -> Verifier {
        Verifier {
            repo,
            secrets,
            clock: wall(),
            named: Mutex::default(),
        }
    }

    /// The same verifier judging codes at the time `clock` says.
    pub fn with_clock(mut self, clock: Clock) -> Verifier {
        self.clock = clock;
        self
    }

    /// The sealed secret as it is stored.
    pub fn seal(&self, secret: &str) -> ApiResult<String> {
        self.secrets
            .seal(secret)
            .map_err(|e| ApiError::internal(e.to_string()))
    }

    /// The secret behind a stored, sealed one. None when the server secrets cannot open it, as after a restore with another
    /// `HEADLA_SECRET` (issue #1466): a known state and no fault of the request, so its codes are wrong codes to the person.
    /// The log names each cause (a damaged value, each missing key) once for each start of the server, not at every try.
    fn open(&self, sealed: &str) -> Option<String> {
        match self.secrets.open(sealed) {
            Ok(secret) => Some(secret),
            Err(e) => {
                if self.is_new(&e) {
                    tracing::error!(
                        event = "two_factor_key_not_opened",
                        error = %e,
                        "the key of an authenticator app was sealed with another server secret (or is damaged), so its codes are refused"
                    );
                }
                None
            }
        }
    }

    /// Whether `cause` was not named in the log since the start; from now on it is.
    fn is_new(&self, cause: &SecretError) -> bool {
        let mut named = self.named.lock().unwrap_or_else(PoisonError::into_inner);
        named.insert(cause.clone())
    }

    /// The step of `typed` when it is a right authenticator code for the stored secret of
    /// `user`; nothing is used up (the setup confirms with it, then stores the step). No code is right for a secret that
    /// cannot be opened.
    pub fn totp_step(&self, user: &User, typed: &str) -> Option<i64> {
        let secret = self.open(user.totp_secret_enc.as_deref()?)?;
        totp::check(&secret, typed, (self.clock)())
    }

    /// Whether `typed` is a right code for a person with two-factor on, and use it up: an
    /// authenticator code is taken for its step (a second use of the same step fails), a
    /// recovery code for good.
    pub async fn accept(&self, user: &User, typed: &str) -> ApiResult<bool> {
        Ok(self.accept_factor(user, typed).await?.is_some())
    }

    /// [`accept`](Self::accept), saying which factor it was (its id: `totp` for an authenticator code,
    /// `recovery_code`); None when the code is wrong or was used before. The factor that recognises the
    /// code decides (`auth/factors`).
    pub async fn accept_factor(&self, user: &User, typed: &str) -> ApiResult<Option<&'static str>> {
        match self.find(user, typed).await? {
            Some(found) => self.use_up(user, found).await,
            None => Ok(None),
        }
    }

    /// The code `typed` stands for when it is a right one, without using it up: for a proof with costly work between the two
    /// ([`use_up`](Self::use_up)).
    pub async fn find(&self, user: &User, typed: &str) -> ApiResult<Option<FoundCode>> {
        let Some(factor) = factors::recognising(typed) else {
            return Ok(None);
        };
        let code = factor.find(self, user, typed).await?;
        Ok(code.map(|code| FoundCode { factor, code }))
    }

    /// Use `found` up: the id of its factor, or None when the code was used before, also since it was found.
    pub async fn use_up(&self, user: &User, found: FoundCode) -> ApiResult<Option<&'static str>> {
        let FoundCode { factor, code } = found;
        Ok(factor.use_up(self, user, code).await?.then(|| factor.id()))
    }

    /// The repository of the codes, for the factors.
    pub(crate) fn repository(&self) -> &Arc<dyn TwoFactorRepository> {
        &self.repo
    }
}
