//! Whose database connections a request takes (issue #1861): a caller who is not signed in has those of the visitors. It is known in steps,
//! because who sent a request is looked up in the database too. A token that may be somebody's has its look-up, and what is read before it,
//! on the connections visitors cannot hold, so a signed-in person never waits behind them; the extractor of the caller then says what the
//! token turned out to be. A route that asks nobody who they are answers a visitor, whatever token came along.
//!
//! The routes of [`SIGN_IN`] are the exception (issue #1924): they have connections that the queries of visitors cannot take, so nobody is
//! kept from signing in. The path alone says so, whatever token came along.

use crate::http::extract::bearer_token;
use crate::http::state::AppState;
use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;
use headla_services::Whose;

/// The paths a person needs who is signed out, and the renewal and the end of a session, whose refresh token the route itself looks up:
/// every route of `/auth` and `/setup` that asks nobody who they are. `visitors_tests.rs` compares the list with the router.
const SIGN_IN: [&str; 11] = [
    "/auth/email/confirm",
    "/auth/login",
    "/auth/logout",
    "/auth/methods",
    "/auth/password/forgot",
    "/auth/password/set",
    "/auth/pending",
    "/auth/refresh",
    "/auth/{method}/callback",
    "/auth/{method}/start",
    "/setup",
];

/// Is `path` one of [`SIGN_IN`]? A part in braces stands for any one part.
fn signs_in(path: &str) -> bool {
    let sent: Vec<&str> = path.split('/').collect();
    SIGN_IN.iter().any(|known| {
        let known: Vec<&str> = known.split('/').collect();
        let fits = |(k, s): (&&str, &&str)| k == s || (k.starts_with('{') && !s.is_empty());
        known.len() == sent.len() && known.iter().zip(&sent).all(fits)
    })
}

/// Whose connections `req` takes, as far as its path and its headers tell.
pub fn whose(state: &AppState, req: &Request) -> Whose {
    let token = bearer_token(req.headers());
    if signs_in(req.uri().path()) {
        Whose::SignIn
    } else if state.services.auth.may_be_somebody(token.as_deref()) {
        Whose::Person
    } else {
        Whose::Visitor
    }
}

/// The last layer before the route: a request goes on as a visitor's until the route asks who sent it. A sign-in stays one.
pub async fn unknown_is_a_visitor(req: Request, next: Next) -> Response {
    headla_services::caller_is(true);
    next.run(req).await
}

#[cfg(test)]
#[path = "visitors_tests.rs"]
mod tests;
