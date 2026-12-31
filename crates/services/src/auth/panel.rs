//! "May use the admin" (issue #1119): whether a person may have a browser session of the admin. The API asks before it writes the
//! refresh cookie of a browser (`crates/api/src/auth/handlers/refresh.rs`, the one place that writes it). It limits no request of the
//! API: a refused person still signs in with the tokens in the answer, and the grants decide what they may do.

use super::AuthService;
use crate::shared::crud::CrudService;
use headla_access::panel_allowed;
use headla_core::{ApiError, ApiResult, Caller};
use headla_db::Checked;

/// What a refused person reads.
const REFUSED: &str = "This account may not use the admin.";

impl AuthService {
    /// Is `e` the refusal of [`panel_allowed`](AuthService::panel_allowed)? A 403 of a sign-in has other causes, whose advice differs.
    pub fn is_panel_refusal(e: &ApiError) -> bool {
        matches!(e, ApiError::ForbiddenBecause(why) if why == REFUSED)
    }

    /// Refuses (403) a person whose roles do not let them use the admin, and ends the session `acc` came with, so nothing of the
    /// refused browser session is left. Their roles are read now, not from the token.
    pub async fn panel_allowed(&self, acc: &Caller) -> ApiResult<()> {
        let (Some(user), Some(_)) = (acc.user.as_deref(), &acc.session) else {
            return Err(ApiError::forbidden());
        };
        let a = self.access().await?;
        if panel_allowed(&a, &a.roles_of(user)) {
            return Ok(());
        }
        tracing::warn!(
            event = "panel_refused",
            user,
            "a browser session was refused: no role of the person may use the admin"
        );
        self.end_browser_session(acc).await;
        Err(ApiError::ForbiddenBecause(REFUSED.into()))
    }

    /// End the session `acc` came with, whose browser gets no refresh cookie: refused, or whether it may have one could not be read
    /// (issue #1251). Nobody gets the tokens of the session, so a row that cannot be removed (logged) only runs out by itself.
    pub async fn end_browser_session(&self, acc: &Caller) {
        let (Some(user), Some(session)) = (acc.user.as_deref(), acc.session.as_deref()) else {
            return;
        };
        let ended = self
            .sessions
            .delete_one(user, session, &Checked::AnyRoles)
            .await;
        if let Err(e) = ended {
            tracing::warn!(event = "panel_session_not_ended", user, error = %e, "could not remove a browser session that gets no cookie");
        }
    }

    /// End the session a sign-in just made, whose `refresh_token` nobody gets because a later step failed (issue #1251). A refusal has
    /// removed it already, which is no fault; a row that cannot be removed (logged) runs out by itself.
    pub async fn end_unanswered_sign_in(&self, refresh_token: &str) {
        match self.logout(refresh_token).await {
            Ok(()) | Err(ApiError::InvalidToken) => {}
            Err(e) => {
                tracing::warn!(event = "sign_in_not_ended", error = %e, "could not remove the session of a sign-in that failed");
            }
        }
    }
}

#[cfg(test)]
#[path = "panel_tests.rs"]
mod tests;
