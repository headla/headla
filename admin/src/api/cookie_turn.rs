//! The requests that set or clear the refresh cookie of the session, one at a time (issues #550 and #1230). The server takes each
//! refresh token once and answers with a new cookie, or clears it: of two such requests on their way together one carries a token the
//! other has replaced, is refused, and its answer clears the cookie of a session that is still good. So each waits until the one before
//! it was answered, a renewal like any other.
//!
//! A request in its turn runs in a task of its own that is never dropped: its answer changes the cookie even when the page that asked is
//! gone, so the next one waits for it all the same.

use super::after_save::renews_session;
use futures_util::future::{LocalBoxFuture, Shared};
use futures_util::FutureExt;
use std::cell::RefCell;
use std::future::Future;

/// Every `/auth/` path whose answer sets or clears the refresh cookie. `crates/arch/tests/cookie_paths.rs` fails for an `/auth/` path of
/// the admin that is neither here nor in its list of paths that never touch the cookie.
const COOKIE_PATHS: &[&str] = &[
    "/auth/login",
    "/auth/logout",
    "/auth/refresh",
    "/auth/pending",
    "/auth/password/change",
    "/auth/2fa/enable",
    "/auth/2fa/disable",
    "/auth/2fa/codes",
];

/// A request that may be waited for by several callers.
pub(super) type Turn<T> = Shared<LocalBoxFuture<'static, T>>;

thread_local! {
    /// The end of the latest request that sets or clears the cookie; each waits for the one before it.
    static LAST: RefCell<Option<Turn<()>>> = const { RefCell::new(None) };
}

/// Does the answer of this request set or clear the refresh cookie, so that it waits for a renewal on its way? Besides the `/auth/` paths
/// these are the changes of a person or a role that renew the caller's own session.
pub(super) fn waits_for_renewal(method: &str, path: &str) -> bool {
    COOKIE_PATHS.contains(&path) || renews_session(method, path)
}

/// Run `request` once every request that took its turn before was answered. It runs to its end even when the caller is dropped. It must
/// not take a turn itself: it would wait for its own end.
pub(super) fn in_turn<T: Clone + 'static>(request: impl Future<Output = T> + 'static) -> Turn<T> {
    let before = LAST.take();
    let turn = async move {
        if let Some(before) = before {
            before.await;
        }
        request.await
    }
    .boxed_local()
    .shared();
    let ended = turn.clone().map(|_| ()).boxed_local().shared();
    LAST.set(Some(ended.clone()));
    dioxus::core::spawn_forever(ended);
    turn
}
