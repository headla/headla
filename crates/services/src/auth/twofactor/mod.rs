//! Two-factor sign-in with TOTP (authenticator apps) and recovery codes (OWASP ASVS V2.8 and
//! V2.6). A person starts the setup (a secret, a QR code), confirms it with a code (which
//! also gives them ten recovery codes, shown once), and from then on signing in asks for a
//! code. Turning it off or making new recovery codes asks for the password and a code.
//! Administrators can require it per role, and can reset it for someone who lost their
//! device, after proving who they are again (issue #564). Wrong codes count against the rate limit like wrong passwords (scope `2fa`, through
//! `Limiter::attempt`): a wrong answer counts for the person and the address, a right one clears
//! only the person's count.

mod codes;
mod parts;
mod totp;
mod verify;

pub use codes::matches as code_matches;
pub use parts::{TwoFactorChecks, TwoFactorRepos};
pub use totp::{code_at, current_code, looks_like_totp, Enrollment};
pub use verify::Verifier;

use crate::auth::reauth::{Need, Proof, Reauth};
use crate::auth::{address, verify_password, Limiter, OwnRaise, Verdict};
use crate::shared::context::Context;
use crate::shared::crud::CrudService;
use crate::users::{account_of, check_account, check_sign_in};
use headla_core::*;
use headla_db::{SessionRepository, SettingsRepository, TwoFactorRepository, UserRepository};
use std::future::Future;
use std::sync::Arc;

/// The counters of two-factor attempts (apart from sign-in).
const SCOPE: &str = "2fa";

/// Where a person stands with two-factor sign-in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TwoFactorStatus {
    pub enabled: bool,
    /// A role of theirs requires it.
    pub required: bool,
    /// Recovery codes not used yet.
    pub codes_left: usize,
}

pub struct TwoFactorService {
    ctx: Arc<Context>,
    users: Arc<dyn UserRepository>,
    sessions: Arc<dyn SessionRepository>,
    settings: Arc<dyn SettingsRepository>,
    repo: Arc<dyn TwoFactorRepository>,
    verifier: Arc<Verifier>,
    limiter: Arc<Limiter>,
    reauth: Arc<Reauth>,
}

crate::opaque_debug!(TwoFactorService);

impl CrudService for TwoFactorService {
    fn ctx(&self) -> &Context {
        &self.ctx
    }
}

/// The right to use codes is refused after too many wrong ones.
fn wrong_code() -> ApiError {
    ApiError::field("code", "That code is not right.")
}

impl TwoFactorService {
    pub fn new(
        ctx: Arc<Context>,
        repos: TwoFactorRepos,
        checks: TwoFactorChecks,
    ) -> TwoFactorService {
        TwoFactorService {
            ctx,
            users: repos.users,
            sessions: repos.sessions,
            settings: repos.settings,
            repo: repos.two_factor,
            verifier: checks.verifier,
            limiter: checks.limiter,
            reauth: checks.reauth,
        }
    }

    /// The signed-in person, as the database has them now.
    async fn own(&self, acc: &Caller) -> ApiResult<User> {
        let id = acc.user.as_deref().ok_or_else(ApiError::forbidden)?;
        account_of(&*self.users, id)
            .await?
            .ok_or_else(ApiError::forbidden)
    }

    async fn log(&self, acc: &Caller, action: &str, user_id: &str) {
        let audit = Audit::new(acc, action, "users", user_id);
        if let Err(e) = self.users.log_event(audit).await {
            tracing::error!(error = %e, action, "could not record a two-factor change");
        }
    }

    /// After a raise of the caller's own version: the rows of their other sessions go (cleanup, the raise ended them already).
    async fn ended_others(&self, acc: &Caller, user_id: &str) {
        crate::auth::sessions::remove_rows(self.sessions.as_ref(), user_id, acc.session.as_deref())
            .await;
    }

    /// Where the signed-in person stands.
    pub async fn status(&self, acc: &Caller) -> ApiResult<TwoFactorStatus> {
        let user = self.own(acc).await?;
        let required = self.access().await?.requires_two_factor(&acc.roles);
        let codes_left = if user.totp_enabled {
            self.repo.unused_codes(&user.id).await?.len()
        } else {
            0
        };
        Ok(TwoFactorStatus {
            enabled: user.totp_enabled,
            required,
            codes_left,
        })
    }

    /// Start (or restart) the setup: a new secret that does nothing until it is confirmed.
    pub async fn begin(&self, acc: &Caller) -> ApiResult<Enrollment> {
        let user = self.own(acc).await?;
        let secret = totp::new_secret();
        let sealed = self.verifier.seal(&secret)?;
        if !self.repo.begin(&user.id, &sealed).await? {
            return Err(ApiError::conflict("Two-factor sign-in is already on."));
        }
        let project = self.settings.get().await?.project_name;
        totp::enrollment(&secret, &project, &user.email)
    }

    /// Confirm the setup with a code from the app: two-factor is on, and the ten recovery
    /// codes are returned (this is the only time they are shown). The person's token version is raised with it, so every
    /// session of theirs ends (#781, ASVS 5.0.0 V7.4.3); the caller renews their own with the [`OwnRaise`].
    pub async fn enable(&self, acc: &Caller, typed: &str) -> ApiResult<(Vec<String>, OwnRaise)> {
        let user = self.own(acc).await?;
        if user.totp_enabled {
            return Err(ApiError::conflict("Two-factor sign-in is already on."));
        }
        if user.totp_secret_enc.is_none() {
            return Err(ApiError::conflict("Start the setup first."));
        }
        // A right code carries its time step out of the proof, so the step is known whenever the attempt passes.
        let check = async {
            ApiResult::Ok(match self.verifier.totp_step(&user, typed) {
                Some(step) => Verdict::Right(step),
                None => Verdict::Wrong(wrong_code()),
            })
        };
        let step = self
            .limiter
            .attempt(SCOPE, address(acc), &user.id, check)
            .await?;
        let (shown, stored) = codes::generate().await?;
        let version = self.repo.enable(&user.id, step, &stored).await?;
        self.ended_others(acc, &user.id).await;
        self.log(acc, "two_factor_enabled", &user.id).await;
        Ok((shown, OwnRaise::new(&user.id, version)))
    }

    /// The password and a code, both right, or an error. Counted by the limit: a wrong answer
    /// is a failure, both right clear the person's failures. The answer is what `made` makes.
    async fn proof<T>(
        &self,
        acc: &Caller,
        user: &User,
        (password, typed): (&str, &str),
        made: impl Future<Output = ApiResult<T>>,
    ) -> ApiResult<T> {
        let check = self.judge(user, (password, typed), made);
        self.limiter
            .attempt(SCOPE, address(acc), &user.id, check)
            .await
    }

    /// Whether the password and the code are both right (a wrong password is named first). `made` runs once both are, and before
    /// the code is used up: a wrong code costs no work (issue #1607), and a busy server costs no code (issue #1492).
    async fn judge<T>(
        &self,
        user: &User,
        (password, typed): (&str, &str),
        made: impl Future<Output = ApiResult<T>>,
    ) -> ApiResult<Verdict<T>> {
        if !verify_password(password, &user.password_hash).await? {
            let e = ApiError::field("password", "That is not your password.");
            return Ok(Verdict::Wrong(e));
        }
        let Some(found) = self.verifier.find(user, typed).await? else {
            return Ok(Verdict::Wrong(wrong_code()));
        };
        let made = made.await?;
        Ok(match self.verifier.use_up(user, found).await? {
            Some(_) => Verdict::Right(made),
            None => Verdict::Wrong(wrong_code()),
        })
    }

    /// Turn two-factor off (password and a code needed), unless a role requires it. As with [`Self::enable`], every session of
    /// the person ends (#781); the caller renews their own with the [`OwnRaise`].
    pub async fn disable(&self, acc: &Caller, password: &str, typed: &str) -> ApiResult<OwnRaise> {
        let user = self.own(acc).await?;
        if !user.totp_enabled {
            return Err(ApiError::conflict("Two-factor sign-in is not on."));
        }
        if self.access().await?.requires_two_factor(&acc.roles) {
            return Err(ApiError::conflict(
                "A role of yours requires two-factor sign-in, so it cannot be turned off.",
            ));
        }
        self.proof(acc, &user, (password, typed), async { Ok(()) })
            .await?;
        // Without a second factor a password needs the longer minimum (NIST SP 800-63B-4
        // section 3.1.1.2). The password is known here (it was just proved), so a shorter one
        // has to be replaced first.
        let min = required_length(
            self.settings.get().await?.password_min_length as usize,
            false,
        );
        if password.chars().count() < min {
            return Err(ApiError::field(
                "password",
                format!(
                    "Without two-factor sign-in a password needs at least {min} characters. \
                     Change your password first, then turn two-factor sign-in off."
                ),
            ));
        }
        let version = self.repo.disable(&user.id).await?;
        self.ended_others(acc, &user.id).await;
        self.log(acc, "two_factor_disabled", &user.id).await;
        Ok(OwnRaise::new(&user.id, version))
    }

    /// Ten new recovery codes (password and a code needed); the old ones stop working.
    pub async fn new_codes(
        &self,
        acc: &Caller,
        password: &str,
        typed: &str,
    ) -> ApiResult<Vec<String>> {
        let user = self.own(acc).await?;
        if !user.totp_enabled {
            return Err(ApiError::conflict("Two-factor sign-in is not on."));
        }
        let (shown, stored) = self
            .proof(acc, &user, (password, typed), codes::generate())
            .await?;
        self.repo.replace_codes(&user.id, &stored).await?;
        self.log(acc, "two_factor_codes_renewed", &user.id).await;
        Ok(shown)
    }

    /// An administrator turns two-factor off for someone who lost their device, and signs
    /// them out everywhere (needs `headla:users` update without a column list, and the administrator's password or
    /// code again: a stolen token alone must not remove second factors); an administrator's only by another one, and anybody
    /// else's only with the right to every role they hold (issue #1114). One's own second
    /// factor is turned off through `disable`, which asks for the password and a code. The
    /// reset raises the person's token version in its own transaction, so every session ends
    /// with it (#747); removing the session rows after it is cleanup.
    pub async fn reset(&self, user_id: &str, (acc, proof): (&Caller, Proof<'_>)) -> ApiResult<()> {
        let a = self.access().await?;
        a.require_whole(acc, "headla:users", "update")?;
        if acc.user.as_deref() == Some(user_id) {
            return Err(ApiError::ForbiddenBecause(
                "Turn your own two-factor sign-in off on your account page.".into(),
            ));
        }
        // The person is looked up before the proof (issue #791), so the administrator's code is not used up on an unknown
        // id. An unknown person is refused as forbidden, as every users answer does (#889): no answer tells who exists.
        account_of(&*self.users, user_id)
            .await?
            .ok_or_else(ApiError::forbidden)?;
        let roles = self.users.roles(user_id).await?;
        let checked = check_account(&a, acc, (user_id, &roles))?;
        check_sign_in(&a, acc, &roles)?;
        self.reauth
            .confirm(acc, proof, Need::PasswordOrCode)
            .await?;
        self.repo.reset(user_id, &checked).await?;
        crate::auth::sessions::remove_rows(self.sessions.as_ref(), user_id, None).await;
        self.log(acc, "two_factor_reset", user_id).await;
        Ok(())
    }
}

#[cfg(test)]
mod more_tests;
#[cfg(test)]
mod reset_tests;
#[cfg(test)]
pub(crate) mod support;
#[cfg(test)]
#[path = "twofactor_tests.rs"]
mod tests;
