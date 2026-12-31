//! Fresh tokens after a change that raised the caller's own token version (#575). The raise ends every session of the
//! person, the one that made the change too; that one session is renewed to the raised version, so the person stays
//! signed in where they are. Only a change that raised the version can give an [`OwnRaise`]: its constructor is private
//! to this crate.

use super::{AuthService, Changed};
use crate::users::account_of;
use headla_core::*;

/// The caller's own token version was raised to `version` by a change they made in this request.
#[must_use = "the caller's own session ended: renew it with AuthService::renew_raised"]
#[derive(Debug)]
pub struct OwnRaise {
    user: String,
    version: i64,
}

impl OwnRaise {
    pub(crate) fn new(user: &str, version: i64) -> OwnRaise {
        OwnRaise {
            user: user.to_string(),
            version,
        }
    }
}

impl AuthService {
    /// A new access token and a new refresh token for the caller's session at the raised version; refused when the
    /// raise was of another person, the caller has no session, or the session's version is not exactly one below the
    /// raised one (it missed another raise, #741).
    pub async fn renew_raised(&self, acc: &Caller, raise: OwnRaise) -> ApiResult<Changed> {
        let (Some(id), Some(session)) = (acc.user.as_deref(), acc.session.as_deref()) else {
            return Err(ApiError::forbidden());
        };
        if id != raise.user {
            return Err(ApiError::forbidden());
        }
        let mut user = account_of(&*self.users, id)
            .await?
            .ok_or_else(ApiError::forbidden)?;
        // The version of this change, not a newer one: a later raise by someone else still ends this session.
        user.token_version = raise.version;
        self.fresh_tokens(acc, &user, session, Some(raise.version))
            .await
    }
}
