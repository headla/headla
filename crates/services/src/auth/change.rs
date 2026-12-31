//! Changing your own password (OWASP ASVS V2.1.5, V3.3.2): the current password and the
//! new one are needed, the new one must meet the rules, every OTHER session of the person
//! ends through the raised token version (their access tokens are refused and their refresh
//! tokens no longer renew, #573; their rows are removed as cleanup) and this session stays
//! signed in with a new access token and carries the new version (moved with the raise, in its transaction, #741). A person who changed their own roles gets new tokens for
//! their session the same way (#574).

use super::passwords::hash_password;
use super::{address, verify_password, AuthService, Rotation, SessionAfterSave, Verdict};
use crate::auth::password_check::{check, two_factor_applies, PasswordFor};
use crate::shared::crud::CrudService;
use crate::users::{account_of, OwnSession};
use headla_core::*;
use headla_db::{Basis, Checked, PersonChange, Raise};

/// The answer to a current password that is wrong, or that was replaced before the new one was written (issue #1294).
const NOT_CURRENT: &str = "That is not your current password.";

/// The scope of wrong "current password" answers.
const CHANGE: &str = "change";

/// What a password change gives back: a new access token and a new refresh token for the
/// session that stays (the person has just proved who they are, so the session is renewed).
pub struct Changed {
    pub access_token: String,
    /// Lifetime of the access token in milliseconds.
    pub expires: i64,
    pub refresh: Rotation,
}

impl std::fmt::Debug for Changed {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Changed")
            .field("access_token", &"[redacted]")
            .field("expires", &self.expires)
            .field("refresh", &"[redacted]")
            .finish()
    }
}

impl AuthService {
    /// Change the password of the signed-in person. Once the new password is saved the answer is never an error: this session gets
    /// new tokens, or, when renewing it fails, [`SessionAfterSave::Ended`] (#748).
    pub async fn change_password(
        &self,
        acc: &Caller,
        current: &str,
        new: &str,
    ) -> ApiResult<SessionAfterSave> {
        let (Some(id), Some(session)) = (acc.user.as_deref(), acc.session.as_deref()) else {
            return Err(ApiError::forbidden());
        };
        let mut user = self.proven(acc, id, current).await?;
        let settings = self.settings.get().await?;
        let two_factor = two_factor_applies(&self.ctx, &user).await?;
        check(
            &self.ctx,
            &settings,
            new,
            &PasswordFor::of(&user, two_factor),
        )
        .await?;
        if new == current {
            return Err(ApiError::field(
                "password",
                "Choose a password you have not used just now.",
            ));
        }
        let hash = hash_password(new).await?;
        let mut audit = Audit::new(acc, "password_changed", "users", id);
        self.attach_changed_notice(&user, &mut audit).await;
        // The raise and this session's move to the raised version are one transaction, so a renewal of this session between the
        // save and the new tokens below cannot end it (#741).
        let raise = Raise::EndOthers(session);
        let change = PersonChange {
            password_hash: Some(&hash),
            ..PersonChange::of(id)
        };
        let first = Basis::Password(&user.password_hash);
        let saved = self.users.update_if(&change, first, raise, audit.clone());
        let saved = match saved.await? {
            Some(saved) => Some(saved),
            // A sign-in may have renewed the hash of the same password since it was checked (issue #1506): check the stored one.
            None => {
                let now = self.proven(acc, id, current).await?.password_hash;
                let again = Basis::Password(&now);
                self.users.update_if(&change, again, raise, audit).await?
            }
        };
        let saved = saved.ok_or_else(|| ApiError::field("current_password", NOT_CURRENT))?;
        user.token_version = saved.version;
        Ok(self.after_saved(acc, &user, session, saved.kept).await)
    }

    /// The person `id` of `acc`, once `current` is proved to be their password. Only the current password counts for the limit;
    /// the rules of the new one come after it. The person is read inside the proof, so a locked caller costs no read (#752).
    async fn proven(&self, acc: &Caller, id: &str, current: &str) -> ApiResult<User> {
        let current_ok = async {
            let user = account_of(&*self.users, id)
                .await?
                .ok_or_else(ApiError::forbidden)?;
            ApiResult::Ok(if verify_password(current, &user.password_hash).await? {
                Verdict::Right(user)
            } else {
                Verdict::Wrong(ApiError::field("current_password", NOT_CURRENT))
            })
        };
        self.limiter
            .attempt(CHANGE, address(acc), id, current_ok)
            .await
    }

    /// The steps after the new password of `user` is saved: the lock is lifted, the other sessions' rows are removed and this
    /// `session` is renewed. None of them fails the change.
    async fn after_saved(
        &self,
        acc: &Caller,
        user: &User,
        session: &str,
        kept: bool,
    ) -> SessionAfterSave {
        let id = user.id.as_str();
        self.password_lifted(user, acc, "password_changed").await;
        // The raised version already ends the other sessions: removing their rows is cleanup, and a failure is logged, never returned.
        match self.sessions.delete_others(id, session).await {
            Ok(ended) => tracing::info!(user = id, ended, "password changed; other sessions ended"),
            Err(e) => {
                tracing::warn!(user = id, error = %e, "password changed; could not remove the other sessions")
            }
        }
        self.written().await;
        self.renew_after_change(acc, user, session, kept).await
    }

    /// This session after the saved password change (#748): new tokens, or `Ended`. The save moved a `kept` session to the
    /// raised version, so a failed renewal also removes its row: else its old refresh token would still renew it.
    async fn renew_after_change(
        &self,
        acc: &Caller,
        user: &User,
        session: &str,
        kept: bool,
    ) -> SessionAfterSave {
        if !kept {
            // The session had missed another raise, so it has ended: the person signs in again with the new password.
            return SessionAfterSave::of(acc, Err(ApiError::invalid_token()));
        }
        let renewal = self.fresh_tokens(acc, user, session, None).await;
        if renewal.is_err() {
            self.end_unrenewed(acc, &user.id, session).await;
        }
        SessionAfterSave::of(acc, renewal)
    }

    /// End `session` of the person `id`, whose renewal failed after the save (#786). Its row is removed; when that fails, the
    /// person's token version is raised once more, so the old refresh token of the row, which carries the version of the save,
    /// no longer renews it. Only when both fail is the session left, and that is logged as an error.
    async fn end_unrenewed(&self, acc: &Caller, id: &str, session: &str) {
        let Err(e) = self
            .sessions
            .delete_one(id, session, &Checked::AnyRoles)
            .await
        else {
            return;
        };
        tracing::warn!(user = id, error = %e, "password changed; could not remove the session whose renewal failed");
        let raised = async {
            let audit = Audit::new(acc, "session_ended", "users", id);
            let nothing = PersonChange::of(id);
            let ended = self.users.update(&nothing, None, Raise::EndAll, audit);
            ended.await
        };
        match raised.await {
            Ok(_) => self.written().await,
            Err(e) => {
                tracing::error!(user = id, error = %e, "password changed; the session whose renewal failed could not be ended")
            }
        }
    }

    /// A new access token and a new refresh token for `session` of `user`. `version` is the token version the session moves
    /// to (`None` when it already carries it).
    pub(super) async fn fresh_tokens(
        &self,
        acc: &Caller,
        user: &User,
        session: &str,
        version: Option<i64>,
    ) -> ApiResult<Changed> {
        Ok(Changed {
            access_token: self.access_token_for(user, session).await?,
            expires: ACCESS_TOKEN_TTL_MS,
            refresh: self.rotate_to(acc, version).await?,
        })
    }
}

impl AuthService {
    /// New tokens for the caller's own session after a change of the caller that raised their token version (#574: they changed
    /// their own roles; OWASP ASVS 5.0.0 V7.2.4, a new session token after a change of privilege). The session carries the new
    /// version and gets a new refresh token, so the one from before the change no longer renews. `Kept` gives nothing.
    pub async fn renew_own(&self, acc: &Caller, own: OwnSession) -> ApiResult<Option<Changed>> {
        let (OwnSession::Renew(version), Some(id), Some(session)) =
            (own, acc.user.as_deref(), acc.session.as_deref())
        else {
            return Ok(None);
        };
        let mut user = account_of(&*self.users, id)
            .await?
            .ok_or_else(ApiError::forbidden)?;
        // The version this change raised to, not a newer one: a later raise by someone else still ends this session (#741).
        user.token_version = version;
        self.fresh_tokens(acc, &user, session, Some(version))
            .await
            .map(Some)
    }
}

#[cfg(test)]
#[path = "change_tests.rs"]
mod tests;
