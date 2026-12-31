//! The caller's own session in the answer of a saved change (#748): a change of their own roles, password or second factor
//! (#781), or the delete of a role they hold, renews the session they are in. The answer carries the new access token, which is kept, or says the session
//! ended because renewing it failed: the change is saved, so the admin says "Saved. Sign in again." and shows the sign-in page.

use super::refused::Refused;
use crate::app::state::AppState;
use crate::i18n::t;
use dioxus::prelude::ReadableExt;
use headla_wire::auth_saved::{SavedAnswer, SessionSlot};
use serde_json::Value;

/// What an answer says about the caller's own session.
#[derive(Debug, PartialEq)]
pub enum OwnSession {
    /// Nothing: the session goes on as it is.
    Untouched,
    /// A new access token for this session.
    Renewed(String),
    /// The change is saved and the session ended: sign in again.
    Ended,
}

/// Where an answer that renews the caller's own session carries it.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Carrier {
    /// A changed user (`PATCH /users/{id}`), or two-factor sign-in turned on (beside the recovery codes): in `data.session` only.
    User,
    /// A password change, two-factor sign-in turned off, or a role delete: `data` is the session (or holds `session: "ended"`); a role delete whose later step
    /// failed carries it as the `session` member of the problem.
    Session,
}

/// The request that turns two-factor sign-in on.
const TWO_FACTOR_ON: (&str, &str) = ("POST", "/auth/2fa/enable");

/// Where the answer of `method path` carries the caller's own session; none for a request whose answer never renews it (an item
/// may well have a field called `session`).
fn carrier(method: &str, path: &str) -> Option<Carrier> {
    let one = |prefix: &str| {
        path.strip_prefix(prefix)
            .is_some_and(|id| !id.is_empty() && !id.contains('/'))
    };
    match method {
        "PATCH" if one("/users/") => Some(Carrier::User),
        "POST" if (method, path) == TWO_FACTOR_ON => Some(Carrier::User),
        "POST" if path == "/auth/password/change" || path == "/auth/2fa/disable" => {
            Some(Carrier::Session)
        }
        "DELETE" if one("/roles/") => Some(Carrier::Session),
        _ => None,
    }
}

/// Whether a request is one of the changes whose answer renews the caller's own session.
pub(super) fn renews_session(method: &str, path: &str) -> bool {
    carrier(method, path).is_some()
}

/// The session an answer carries, as the caller's own session.
fn own(slot: &SessionSlot) -> OwnSession {
    match slot {
        SessionSlot::Ended => OwnSession::Ended,
        SessionSlot::Renewed(token) => OwnSession::Renewed(token.clone()),
    }
}

/// What the answer `body` of `method path` says about the caller's own session. The answer is read as the `SavedAnswer` of
/// `headla-wire`; the first place that holds a session counts.
pub fn own_session((method, path): (&str, &str), body: &Value) -> OwnSession {
    let answer = SavedAnswer::of(body);
    let in_data = answer.members().session.0;
    let found = match carrier(method, path) {
        None => None,
        Some(Carrier::User) => in_data,
        // `data` itself is the renewed session (an object), never the bare "ended": that comes as `data.session`.
        Some(Carrier::Session) => answer.data_as_session().or(in_data).or(answer.session.0),
    };
    found.as_ref().map_or(OwnSession::Untouched, own)
}

/// Whether `asked` is a change of a person other than `me`, the signed-in person (#786). The server renews the session only
/// after a change of the caller themself, so the answer of a change of anyone else is never read for it: a field of the users
/// collection called `session` must not sign the admin out or replace their token. Unknown, `me` owns only `/users/me`.
fn of_another_person((method, path): (&str, &str), me: Option<&str>) -> bool {
    let Some(id) = path.strip_prefix("/users/") else {
        return false;
    };
    method == "PATCH" && id != "me" && Some(id) != me
}

/// What the answer `body` of `asked` says about the session of the person signed in to `st`.
fn callers_session(st: AppState, asked: (&str, &str), body: &Value) -> OwnSession {
    let me = st.me.peek().as_ref().map(|m| m.user.id.clone());
    if of_another_person(asked, me.as_deref()) {
        return OwnSession::Untouched;
    }
    own_session(asked, body)
}

/// Keep the new access token the answer `body` gives the caller's own session. The request does this inside its turn (`client::send_as`),
/// before the next one in line is sent (issue #1298).
pub(super) fn keep_renewed(st: AppState, asked: (&str, &str), body: &Value) {
    if let OwnSession::Renewed(access_token) = callers_session(st, asked, body) {
        super::renewal::keep_new_token(st, access_token);
    }
}

/// Follow an answer `body` that says the caller's own session ended: the admin is signed out, "Saved. Sign in again." shows as a
/// notification, which the sign-in page shows too, and the page that asked is refused with the same message. This comes after the turn of
/// the request: the sign-out takes a turn of its own. A new token was kept already ([`keep_renewed`]) and may be replaced by now.
pub async fn follow(st: AppState, asked: (&str, &str), body: &Value) -> Result<(), Refused> {
    match callers_session(st, asked, body) {
        OwnSession::Untouched | OwnSession::Renewed(_) => Ok(()),
        OwnSession::Ended => {
            let codes = recovery_codes(asked, body);
            let saved = ended_message(asked, !codes.is_empty());
            st.sign_out().await;
            if codes.is_empty() {
                // The page that asked goes with the sign-out: a notification is shown on the sign-in page too.
                st.notify_once(saved.clone(), true);
            } else {
                // Shown only once: the sign-in page shows the codes the sign-out took from their own page under a notice that says
                // so (#889). The message is only announced: a card would cover the sign-in form, and it is no error.
                st.keep_codes(codes);
                st.announce_once(saved.clone(), false);
            }
            Err(Refused::plain(saved))
        }
    }
}

/// The recovery codes of the answer of turning two-factor sign-in on; none for any other answer.
fn recovery_codes(asked: (&str, &str), body: &Value) -> Vec<String> {
    if asked != TWO_FACTOR_ON {
        return vec![];
    }
    SavedAnswer::of(body)
        .members()
        .recovery_codes
        .0
        .into_iter()
        .flatten()
        .filter_map(|code| code.as_str().map(String::from))
        .filter(|code| !code.is_empty())
        .collect()
}

/// What the person is told when a saved change ended their session. Turning two-factor sign-in on answers the recovery codes:
/// the sign-in page shows them (#889); an answer without them says to make new ones after signing in (#896).
fn ended_message(asked: (&str, &str), codes_kept: bool) -> String {
    match (asked == TWO_FACTOR_ON, codes_kept) {
        (true, true) => t!("api-after-save-two-factor-on-save-codes"),
        (true, false) => t!("api-after-save-two-factor-on-sign-in-again"),
        _ => t!("api-after-save-saved-sign-in-again"),
    }
}

/// The answer of a request, after the caller's own session followed what a saved change says about it.
pub async fn settled(
    st: AppState,
    (method, path): (&str, &str),
    status: u16,
    v: Value,
) -> Result<Value, Refused> {
    follow(st, (method, path), &v).await?;
    super::client::refused(status, v)
}

#[cfg(test)]
#[path = "after_save_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "after_save_follow_tests.rs"]
mod follow_tests;
