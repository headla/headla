//! The caller's own session after a change that is already saved (#748). A change of the caller's own roles or password, or the
//! delete of a role they hold, ends every session of theirs; the session the change came from is then renewed. When that renewal
//! fails the change stays saved: the answer says it was saved and that the caller is signed out, and the failure goes to the log.
//! The raised token version has already ended the session, so nothing more is needed to sign it out.

use super::Changed;
use headla_core::{ApiResult, Caller};

/// What the caller's own session got after a saved change.
#[derive(Debug)]
pub enum SessionAfterSave {
    /// New tokens for the session the change came from.
    Renewed(Changed),
    /// Renewing the session failed: the change is saved, the session has ended and the caller signs in again.
    Ended,
}

impl SessionAfterSave {
    /// The outcome of renewing `acc`'s session after a saved change: a failure is logged and becomes `Ended`, never an error.
    pub fn of(acc: &Caller, renewal: ApiResult<Changed>) -> SessionAfterSave {
        match renewal {
            Ok(done) => SessionAfterSave::Renewed(done),
            Err(e) => {
                let user = acc.user.as_deref().unwrap_or_default();
                tracing::warn!(user, error = %e, "change saved; renewing the caller's session failed, it has ended");
                SessionAfterSave::Ended
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::Rotation;
    use headla_core::ApiError;

    #[test]
    fn a_failed_renewal_is_an_ended_session_and_a_good_one_keeps_its_tokens() {
        let acc = Caller::system(None);
        let failed = SessionAfterSave::of(&acc, Err(ApiError::invalid_token()));
        assert!(matches!(failed, SessionAfterSave::Ended));
        let done = Changed {
            access_token: "a".into(),
            expires: 1,
            refresh: Rotation {
                refresh_token: "r".into(),
                refresh_secs: 2,
                persistent: false,
            },
        };
        let kept = SessionAfterSave::of(&acc, Ok(done));
        assert!(matches!(kept, SessionAfterSave::Renewed(c) if c.access_token == "a"));
    }
}
