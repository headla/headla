//! SessionService: the list of a person's sign-in sessions (device, address, created, last
//! active) and signing them out one by one or all at once. A person manages their own; an
//! administrator with `headla:users` grants manages anyone's (OWASP ASVS V3.3.4, V3.7.1:
//! people can see and end their sessions). An ended session stops working at once: its
//! refresh token is gone and its access tokens are refused on the next request.

use crate::auth::reauth::{Need, Proof, Reauth};
use crate::shared::context::Context;
use crate::shared::crud::CrudService;
use crate::users::{account_of, check_account};
use headla_core::*;
use headla_db::{Checked, SessionRepository, UserRepository};
use serde_json::json;
use std::sync::Arc;

/// Remove the session rows of a person after their token version was raised, all but `keep` (the session of a caller who changed
/// themselves and gets new tokens for it). The raised version already ends the sessions (a renewal refuses them, #573), so this
/// is cleanup: a failure is logged, never returned.
pub(crate) async fn remove_rows(
    sessions: &dyn SessionRepository,
    user_id: &str,
    keep: Option<&str>,
) {
    let removed = match keep {
        Some(keep) => sessions.delete_others(user_id, keep).await.map(|_| ()),
        None => sessions
            .delete_for_user(user_id, &Checked::AnyRoles)
            .await
            .map(|_| ()),
    };
    if let Err(e) = removed {
        tracing::warn!(user = user_id, error = %e, "could not remove the sessions of a raised token version");
    }
}

/// One session as the list shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionInfo {
    pub id: String,
    /// "Firefox on Linux".
    pub device: String,
    pub ip_address: Option<String>,
    pub created: String,
    pub last_active: String,
    /// The session of the request that asked for the list.
    pub current: bool,
}

pub struct SessionService {
    ctx: Arc<Context>,
    users: Arc<dyn UserRepository>,
    sessions: Arc<dyn SessionRepository>,
    reauth: Arc<Reauth>,
}

crate::opaque_debug!(SessionService);

impl CrudService for SessionService {
    fn ctx(&self) -> &Context {
        &self.ctx
    }
}

/// The list entry of a stored session.
pub fn info(s: &Session, current: Option<&str>) -> SessionInfo {
    SessionInfo {
        id: s.id.clone(),
        device: device_name(&s.user_agent),
        ip_address: s.ip_address.clone(),
        created: s.created.clone(),
        last_active: s.last_active.clone(),
        current: current == Some(s.id.as_str()),
    }
}

impl SessionService {
    pub fn new(
        ctx: Arc<Context>,
        users: Arc<dyn UserRepository>,
        sessions: Arc<dyn SessionRepository>,
        reauth: Arc<Reauth>,
    ) -> SessionService {
        SessionService {
            ctx,
            users,
            sessions,
            reauth,
        }
    }

    fn own_id(acc: &Caller) -> ApiResult<&str> {
        acc.user.as_deref().ok_or_else(ApiError::forbidden)
    }

    /// The caller may manage `user_id`'s sessions: their own, or with a `headla:users` grant without a column list, because no declared
    /// field stands for where a person is signed in (issues #1141 and #1142). Anything but reading the list of an
    /// administrator needs an administrator (issue #1093); the answer goes to the write (issue #1122).
    async fn allow(&self, acc: &Caller, user_id: &str, privilege: &str) -> ApiResult<Checked> {
        let manager = if acc.user.as_deref() == Some(user_id) {
            None
        } else {
            let a = self.access().await?;
            a.require_whole(acc, "headla:users", privilege)?;
            (privilege != "select").then_some(a)
        };
        let person = account_of(&*self.users, user_id).await?;
        person.ok_or_else(ApiError::forbidden)?;
        match manager {
            Some(a) => check_account(&a, acc, (user_id, &self.users.roles(user_id).await?)),
            None => Ok(Checked::AnyRoles),
        }
    }

    async fn note(&self, acc: &Caller, action: &str, user_id: &str, count: u64) {
        let mut audit = Audit::new(acc, action, "users", user_id);
        audit.after = Some(json!({"sessions": count}));
        if let Err(e) = self.users.log_event(audit).await {
            tracing::error!(error = %e, action, "could not record a sign-out");
        }
    }

    /// The caller's own sessions.
    pub async fn list_own(&self, acc: &Caller) -> ApiResult<Vec<SessionInfo>> {
        self.list_for(Self::own_id(acc)?, acc).await
    }

    /// Someone's sessions: the caller's own, or anyone's with the whole `headla:users` select grant.
    pub async fn list_for(&self, user_id: &str, acc: &Caller) -> ApiResult<Vec<SessionInfo>> {
        let _ = self.allow(acc, user_id, "select").await?;
        let list = self.sessions.list(user_id).await?;
        let mine = if acc.user.as_deref() == Some(user_id) {
            acc.session.as_deref()
        } else {
            None
        };
        Ok(list.iter().map(|s| info(s, mine)).collect())
    }

    /// Ending one's own sessions asks for the password, or a code (ASVS 5.0.0 V7.5.2: "having
    /// authenticated again with at least one factor"); an administrator ending somebody else's
    /// needs the grant instead.
    async fn reauthenticate(&self, acc: &Caller, user_id: &str, proof: Proof<'_>) -> ApiResult<()> {
        if acc.user.as_deref() == Some(user_id) {
            self.reauth
                .confirm(acc, proof, Need::PasswordOrCode)
                .await?;
        }
        Ok(())
    }

    /// Sign one session out (their own, after proving who they are again, or anyone's with
    /// `headla:users` update).
    pub async fn end(
        &self,
        user_id: &str,
        id: &str,
        (acc, proof): (&Caller, Proof<'_>),
    ) -> ApiResult<()> {
        let checked = self.allow(acc, user_id, "update").await?;
        self.reauthenticate(acc, user_id, proof).await?;
        if !self.sessions.delete_one(user_id, id, &checked).await? {
            return Err(ApiError::not_found("That session is not there any more."));
        }
        self.note(acc, "session_ended", user_id, 1).await;
        Ok(())
    }

    /// Sign out every other session of the caller, keeping this one (offered after a change of
    /// an authentication factor, OWASP ASVS 5.0.0 V7.4.3). Returns how many ended.
    pub async fn end_others(&self, acc: &Caller) -> ApiResult<u64> {
        let (user, keep) = (Self::own_id(acc)?, acc.session.as_deref());
        let Some(keep) = keep else {
            return Err(ApiError::forbidden());
        };
        let n = self.sessions.delete_others(user, keep).await?;
        self.note(acc, "sessions_ended", user, n).await;
        Ok(n)
    }

    /// Sign every session of a person out, this one too when it is theirs (their own after
    /// proving who they are again).
    pub async fn end_all(
        &self,
        user_id: &str,
        (acc, proof): (&Caller, Proof<'_>),
    ) -> ApiResult<u64> {
        let checked = self.allow(acc, user_id, "update").await?;
        self.reauthenticate(acc, user_id, proof).await?;
        let n = self.sessions.delete_for_user(user_id, &checked).await?;
        self.note(acc, "sessions_ended", user_id, n).await;
        Ok(n)
    }
}

#[cfg(test)]
#[path = "sessions/sessions_tests.rs"]
mod tests;
