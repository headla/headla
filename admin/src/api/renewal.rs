//! The renewal of an expired access token with the refresh cookie (the cookie goes along by itself). Only one renewal runs at a
//! time: the server replaces the refresh token each time, so a second one at once would fail; the others wait for it.
//!
//! A request is only ever sent again in the session it was made in (issue #550): with the token the page holds when that token
//! came from the request's own by the renewals of this page, or by an answer that gave the same session a new token. A request of a
//! session that was signed out, or replaced by a new sign-in, ends.
//!
//! A renewal takes its turn among the requests that set or clear the refresh cookie (`cookie_turn.rs`), so it never runs beside a
//! sign-in, a sign-out or a changed password. It runs to its end when every request that waited for it is gone, and counts as under way
//! until then: the `/auth/refresh` request outlives the page, so its answer always arrives.
//!
//! Only an answer that refuses the session ends it. A server that is busy or failed says nothing about the session, so the page keeps
//! it: the request that needed the token fails with the message of that answer, and the next one asks again (issue #1939). The first
//! question of a page that starts, which holds no token yet, is judged by the same rule (`first_token`, issue #1948).

use super::client::{problem, raw};
use super::cookie_turn::{in_turn, Turn};
use super::faults::unreadable;
use super::panel_refusal;
use super::transport::send;
use crate::app::state::{AppState, Session};
use headla_wire::answer;
use headla_wire::auth::AccessToken;
use headla_wire::read::FromJson;
use serde_json::{json, Value};
use std::cell::RefCell;
use std::collections::VecDeque;

/// How many token replacements the page remembers: a request older than that many (several hours of renewals) ends instead of being
/// sent again.
const REMEMBERED: usize = 32;

/// A renewal: the session it gave, None when the session ended, or why there was no answer about the session (it is kept).
type Renewal = Turn<Result<Option<Session>, String>>;

thread_local! {
    /// The latest renewal; it is under way until its answer arrived.
    static RUNNING: RefCell<Option<Renewal>> = const { RefCell::new(None) };
    /// The token replacements of this session: (the token replaced, the token that replaced it), oldest first.
    static REPLACED: RefCell<VecDeque<(String, String)>> = const { RefCell::new(VecDeque::new()) };
}

/// The renewal under way, if there is one.
fn running() -> Option<Renewal> {
    RUNNING.with(|r| r.borrow().as_ref().filter(|t| t.peek().is_none()).cloned())
}

/// Ends when no renewal is under way (at once when none is).
async fn finished() {
    while let Some(renewal) = running() {
        let _ = renewal.await;
    }
}

/// Keep `access_token`, a new token the server gave the session the page holds (a renewal, a changed password, the delete of an own
/// role): a request made with the token it replaces is sent again with it.
pub(super) fn keep_new_token(st: AppState, access_token: String) {
    if let Some(old) = st.token().filter(|old| old.access_token != access_token) {
        REPLACED.with(|r| {
            let mut r = r.borrow_mut();
            r.push_back((old.access_token, access_token.clone()));
            if r.len() > REMEMBERED {
                r.pop_front();
            }
        });
    }
    st.save_session(Some(Session { access_token }));
}

/// Does an answer with this status say that the session is over? Any other failure (429, 5xx) leaves it as it is.
pub fn refuses_the_session(status: u16) -> bool {
    matches!(status, 401 | 403)
}

/// The access token in the answer to a renewal; None when it refuses the session (the reason is kept for the sign-in page), and the
/// message when it says nothing about the session.
fn token_of(status: u16, v: &Value) -> Result<Option<String>, String> {
    if status != 200 {
        let (code, message) = problem(v);
        if !refuses_the_session(status) {
            return Err(message);
        }
        if panel_refusal::is_refusal(&code, &message) {
            panel_refusal::mark();
        }
        return Ok(None);
    }
    let (data, _) = answer::open(v).map_err(unreadable)?;
    let token = AccessToken::from_json(&data).map_err(unreadable)?;
    Ok(Some(token.access_token))
}

/// The access token a page that starts gets for the refresh cookie of an earlier visit; None when there is no session (any more), and why
/// not when the server could not be reached or could not answer, which says nothing about the session (issue #1948).
pub async fn first_token() -> Result<Option<String>, String> {
    let (status, v) = raw("POST", "/auth/refresh", Some(json!({}))).await?;
    token_of(status, &v)
}

/// Ask for a new access token for `old` and keep it; None when the session ended, the message when the server gave no answer about it
/// (the session is kept). Nothing is asked when the page no longer holds `old` once the renewal has its turn. The answer only replaces
/// or ends `old`: what the page holds instead by the time it arrives is kept as it is, and given when it is a newer token of the same
/// session (issue #1230).
async fn renew_now(st: AppState, old: Session) -> Result<Option<Session>, String> {
    if !holds(st, &old) {
        return Ok(renewed_from(st, &old));
    }
    let (status, v) = send("POST", "/auth/refresh", Some(&json!({})), None).await?;
    if !holds(st, &old) {
        return Ok(renewed_from(st, &old));
    }
    let Some(token) = token_of(status, &v)? else {
        st.save_session(None);
        return Ok(None);
    };
    keep_new_token(st, token);
    Ok(st.token())
}

/// Start the renewal of `old`, which runs until its answer arrived even when the caller is dropped.
fn start(st: AppState, old: Session) -> Renewal {
    let renewal = in_turn(renew_now(st, old));
    RUNNING.with(|r| *r.borrow_mut() = Some(renewal.clone()));
    renewal
}

/// Does the page still hold the session `old`?
pub(super) fn holds(st: AppState, old: &Session) -> bool {
    st.token()
        .is_some_and(|s| s.access_token == old.access_token)
}

/// The token the page holds, when it is `old` or replaced it in the same session (by renewals or answers that gave a new token); None
/// after a sign-out or a new sign-in, and when `old` is older than the replacements remembered.
pub(super) fn renewed_from(st: AppState, old: &Session) -> Option<Session> {
    let now = st.token()?;
    if now == *old {
        return Some(now);
    }
    let mut at = old.access_token.clone();
    // The replacements are kept in order, so one pass follows the whole chain.
    REPLACED.with(|r| {
        for (from, to) in r.borrow().iter() {
            if *from == at {
                at.clone_from(to);
            }
        }
    });
    (at == now.access_token).then_some(now)
}

/// The token to send a request of `old` again with, after the server refused `old` as expired: a renewal of `old` (only one at a
/// time, even when several requests found it expired together), or the newer token of the same session when it was renewed
/// already. None when the session of `old` ended: the request is never sent again in another session.
pub(super) async fn renew(st: AppState, old: &Session) -> Result<Option<Session>, String> {
    finished().await;
    if !holds(st, old) {
        return Ok(renewed_from(st, old));
    }
    start(st, old.clone()).await
}

#[cfg(test)]
#[path = "renewal_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "renewal_together_tests.rs"]
mod together_tests;

#[cfg(test)]
#[path = "cookie_turn_tests.rs"]
mod turn_tests;
