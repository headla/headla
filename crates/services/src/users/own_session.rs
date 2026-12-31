//! What a change of a person means for their sessions (#573, #574): which changes end every session of theirs, and whether the
//! caller who changed themselves needs new tokens for the session they are in.

use super::UserService;
use headla_core::{Caller, User};

/// Whether the caller's own session must get new tokens after a change of a person. A change that raised the caller's own token
/// version ends every session of theirs, the current one too, unless the answer carries new tokens for it: so no caller may drop
/// this value, it goes to `AuthService::renew_own`.
#[must_use = "a renewed session must reach the caller: pass it to AuthService::renew_own"]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OwnSession {
    /// The caller's session goes on with the tokens it has.
    Kept,
    /// The caller changed their own roles, which raised their token version to this one: their current session needs a new access
    /// token and a new refresh token at it.
    Renew(i64),
}

impl OwnSession {
    /// The caller's own session after a change of the person `id` (now `new`) that raised their token version to `raised` (none:
    /// their sessions go on): the caller who changed themselves and stays active keeps a session, with new tokens at the raised
    /// version; anyone else's sessions are not the caller's.
    pub(super) fn after(acc: &Caller, (id, new): (&str, &User), raised: Option<i64>) -> OwnSession {
        let own = acc.user.as_deref() == Some(id) && acc.session.is_some();
        match raised {
            Some(version) if own && new.status == "active" => OwnSession::Renew(version),
            _ => OwnSession::Kept,
        }
    }
}

/// Whether a change of a person ends every session of theirs through a raised token version: a new password set by an
/// administrator, an account that stops being active (#573), or a new role set (#574; the same roles in another order are no
/// change). `roles` are the roles before the change and the ones it sets, if any.
pub(super) fn ends_sessions(
    (old, new): (&User, &User),
    password: bool,
    roles: (&[String], Option<&[String]>),
) -> bool {
    let stops = old.status == "active" && new.status != "active";
    let (before, after) = roles;
    password || stops || after.is_some_and(|after| !super::membership::same(before, after))
}

impl UserService {
    /// After a change that ended every session of the person `id`: remove their rows, all but the caller's own when it is renewed.
    pub(super) async fn remove_ended(&self, id: &str, acc: &Caller, own: OwnSession) {
        let keep = acc
            .session
            .as_deref()
            .filter(|_| matches!(own, OwnSession::Renew(_)));
        crate::auth::sessions::remove_rows(self.sessions.as_ref(), id, keep).await;
    }
}

// The closest test is `a_change_of_the_roles_keeps_both_lists_and_any_other_change_keeps_none` in membership.rs: it checks the
// audit of a role change, not which changes end sessions, and that module tests its own functions only. Through the service the
// status rule cannot be seen (a person who is not active is refused anyway), so `ends_sessions` is checked here directly.
#[cfg(test)]
mod tests {
    use super::ends_sessions;
    use headla_core::User;

    fn person(status: &str) -> User {
        User {
            status: status.into(),
            ..Default::default()
        }
    }

    fn list(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn only_a_password_a_stop_of_an_active_account_or_new_roles_end_the_sessions() {
        let (active, suspended) = (person("active"), person("suspended"));
        let editor = list(&["editor"]);
        let none: (&[String], Option<&[String]>) = (&editor, None);
        // Changes that end every session.
        assert!(ends_sessions((&active, &suspended), false, none));
        assert!(ends_sessions((&active, &active), true, none));
        let added = list(&["editor", "admin"]);
        assert!(ends_sessions(
            (&active, &active),
            false,
            (&editor, Some(&added))
        ));
        // Changes that do not: an account that was not active stays so, becomes active, or keeps its roles.
        assert!(!ends_sessions((&suspended, &suspended), false, none));
        assert!(!ends_sessions(
            (&suspended, &person("archived")),
            false,
            none
        ));
        assert!(!ends_sessions((&suspended, &active), false, none));
        assert!(!ends_sessions((&active, &active), false, none));
        let reordered = list(&["admin", "editor"]);
        assert!(!ends_sessions(
            (&active, &active),
            false,
            (&added, Some(&reordered))
        ));
    }
}
