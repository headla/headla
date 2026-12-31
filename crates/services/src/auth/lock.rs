//! The account lock (issue #283): the failed sign-ins of one account, from any address and with a password or a
//! two-factor code, are counted on the account. At the limit of the settings the account is locked for the
//! settings' minutes; while it is locked, a sign-in gets the same answer as a wrong password, and the owner of an active
//! account gets a message of its own with a link that resets the password, which also lifts the lock (within the reset
//! limit of the address and the email). An administrator can lift it too
//! (`UserService::unlock`). Every lock and unlock is an activity entry. The address limit (`limiter.rs`) is
//! separate and still applies.

use super::recovery::RESET;
use super::{AuthService, Origin};
use headla_core::*;
use serde_json::json;

/// The reasons of a rejected sign-in that count against the account: a wrong password, a wrong code.
pub(super) const COUNTED: [&str; 2] = ["wrong_password", "wrong_otp"];

impl AuthService {
    /// Is the account locked at the clock's time?
    pub(super) fn is_locked(&self, user: &User) -> bool {
        let now = (self.ctx.clock)();
        headla_core::auth::account_lock::lock_left(user.locked_until, now) > 0
    }

    /// Count one failed sign-in of `user`. When it is the failure that locks the account, write the lock to the
    /// activity list and queue the reset link. An account that is already locked is not counted again.
    pub(super) async fn count_failed_sign_in(&self, user: &User, from: &Origin) {
        let now = (self.ctx.clock)();
        let settings = match self.settings.get().await {
            Ok(s) => s.lock,
            Err(e) => {
                tracing::error!(error = %e, "could not count a failed sign-in");
                return;
            }
        };
        let until = now.saturating_add(settings.lock_secs());
        let locking = self
            .users
            .fail_sign_in(
                &user.id,
                settings.failures,
                i64::try_from(until).unwrap_or(i64::MAX),
                i64::try_from(now).unwrap_or(i64::MAX),
            )
            .await;
        match locking {
            Ok(true) => self.locked(user, settings, from).await,
            Ok(false) => {}
            Err(e) => tracing::error!(error = %e, "could not count a failed sign-in"),
        }
    }

    /// The account was just locked: the activity entry, with the lock's message stored in the same transaction.
    async fn locked(
        &self,
        user: &User,
        settings: headla_core::auth::account_lock::LockSettings,
        from: &Origin,
    ) {
        tracing::warn!(user = %user.id, "account locked after failed sign-ins");
        let who = from.anonymous_caller();
        let mut audit = Audit::new(&who, "account_locked", "users", &user.id);
        audit.user = Some(user.id.clone());
        audit.after = Some(json!({
            "failures": settings.failures,
            "minutes": settings.minutes,
        }));
        self.attach_lock_message(user, settings.minutes, from, &mut audit)
            .await;
        if let Err(e) = self.users.log_event(audit).await {
            tracing::error!(error = %e, "could not record the lock of an account");
        }
    }

    /// The owner's message about the lock, with a link that sets a new password (and so lifts the lock). Only an
    /// active account gets it, and it counts against the reset limit of the address and the email like a "forgot my
    /// password" request, so locking an account again and again cannot flood its owner with mail.
    async fn attach_lock_message(
        &self,
        user: &User,
        minutes: u32,
        from: &Origin,
        audit: &mut Audit,
    ) {
        if user.status != "active" || !self.ctx.outbox.ready().await {
            return;
        }
        let ip = from.ip.clone().unwrap_or_else(|| "unknown".into());
        if self
            .limiter
            .check_in(RESET, &ip, &user.email)
            .await
            .is_err()
        {
            tracing::info!(user = %user.id, "no lock message: the reset limit of the account is reached");
            return;
        }
        self.limiter.failed_in(RESET, &ip, &user.email).await;
        let mins = minutes.to_string();
        let extra = [("lock_minutes", mins.as_str())];
        if let Err(e) = self
            .attach_reset_link(user, audit, "account_locked", &extra)
            .await
        {
            tracing::error!(error = %e, "could not add the message of a locked account");
        }
    }

    /// A new password ended the lock of `user` (as read before the change, `users::lock::record_password_lift`): the
    /// activity entry. A reset, a change of one's own password and a first password all lift a lock (review of #412).
    pub(super) async fn password_lifted(&self, user: &User, who: &Caller, reason: &str) {
        let now = (self.ctx.clock)();
        crate::users::lock::record_password_lift(&*self.users, (user, now), who, reason).await;
    }
}
