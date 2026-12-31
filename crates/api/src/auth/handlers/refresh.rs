//! How a refresh token reaches the client. The web admin asks for the cookie (`"session":
//! "cookie"`): the token travels in an `HttpOnly` cookie and never in the answer, so scripts
//! cannot read it. Scripts and other API clients get it in the answer, as before, and send it
//! back in a body. Every answer that carries a token says `Cache-Control: no-store` (OWASP
//! Session Management Cheat Sheet, "Web Content Caching and Clear-Site-Data").
//!
//! A browser session is a session of the admin, so the cookie is written in one place, `browser_cookie`, which first asks whether
//! the person may use the admin (issue #1119; `crates/arch/tests/refresh_cookie.rs` fails for any other writer).

use crate::http::cookie;
use crate::http::state::AppState;
use axum::http::HeaderMap;
use headla_core::{ApiError as CoreError, ApiResult, Caller};
use headla_services::{Renewal, RenewalGate, Rotation, Tokens};
use headla_wire::auth::AccessToken;
use serde_json::{json, Value};

/// One header an answer adds.
type Header = (&'static str, String);

/// The headers an answer adds.
pub type Extra = Vec<Header>;

/// A refresh token, whether its session outlives the browser, and the seconds it lasts.
type RefreshToken<'a> = (&'a str, bool, i64);

/// Writes the refresh cookie; only `browser_cookie` makes one. A named type, so the merge gate can try the function with an error.
type CookieWriter = Box<dyn Fn(RefreshToken<'_>) -> Header + Send>;

/// Headers every answer with tokens carries.
pub fn no_store() -> (&'static str, String) {
    ("cache-control", "no-store".into())
}

fn body(access_token: &str, expires: i64, refresh_token: Option<String>) -> Value {
    let body = AccessToken {
        access_token: access_token.to_string(),
        expires,
        refresh_token,
    };
    serde_json::to_value(body).unwrap_or(Value::Null)
}

/// The answer for an API client: the access token and the refresh token, no cookie.
pub fn in_answer(t: &Tokens) -> (Value, Extra) {
    let refresh = Some(t.refresh_token.clone());
    (body(&t.access_token, t.expires, refresh), vec![no_store()])
}

/// The answer for a browser that just signed in: the access token, and the refresh token in the cookie only. Refused (403) for a
/// person who may not use the admin. Without an answer the browser has no tokens, so the session `t` belongs to is ended, whatever
/// the reason (issue #1251).
pub async fn in_browser(s: &AppState, t: &Tokens, ip: Option<&str>) -> ApiResult<(Value, Extra)> {
    let given = async {
        let acc = person_of(s, &t.access_token, ip).await?;
        let cookie = browser_cookie(s, &acc).await?;
        ApiResult::Ok(in_cookie(t, &cookie))
    };
    let given = given.await;
    if given.is_err() {
        let auth = &s.services.auth;
        auth.end_unanswered_sign_in(&t.refresh_token).await;
    }
    given
}

/// The access token in the answer and the refresh token in the `cookie`.
fn in_cookie(t: &Tokens, cookie: &CookieWriter) -> (Value, Extra) {
    let set = cookie((&t.refresh_token, t.persistent, t.refresh_secs));
    (
        body(&t.access_token, t.expires, None),
        vec![no_store(), set],
    )
}

/// Why a browser's renewal gave nothing.
#[derive(Debug)]
pub enum NotRenewed {
    /// The session has ended, or the token is nobody's: the cookie is no use any more.
    Ended(CoreError),
    /// The session stays, so its cookie does too: a role that may not be used from this address (issue #1173), or a fault (#1251).
    Kept(CoreError),
}

/// The renewal of a browser that sent `token` in its cookie. Whether the person may use the admin is asked after the check of the
/// address, whose refusal keeps the session, and before the renewal replaces the token, so a question that cannot be answered costs
/// nobody their session (issue #1251). A browser that raced its own
/// renewal (issue #418) gets an access token and no cookie, so it keeps the new one the renewal sent it.
pub async fn renewed(
    s: &AppState,
    gate: RenewalGate<'_>,
    (token, agent): (&str, Option<&str>),
) -> Result<(Value, Extra), NotRenewed> {
    let Some(acc) = gate.person_of(token).await.map_err(NotRenewed::Kept)? else {
        let refused = gate.refresh_in_browser(token, agent).await.err();
        return Err(not_renewed(
            refused.unwrap_or_else(CoreError::invalid_token),
        ));
    };
    let cookie = browser_cookie(s, &acc).await.map_err(|e| match e {
        CoreError::ForbiddenBecause(_) => NotRenewed::Ended(e),
        _ => NotRenewed::Kept(e),
    })?;
    match gate.refresh_in_browser(token, agent).await {
        Ok(Renewal::New(t)) => Ok(in_cookie(&t, &cookie)),
        Ok(Renewal::Raced(access)) => {
            let expires = headla_core::ACCESS_TOKEN_TTL_MS;
            Ok((body(&access, expires, None), vec![no_store()]))
        }
        Err(e) => Err(not_renewed(e)),
    }
}

/// What the error `e` of a renewal says about the session.
fn not_renewed(e: CoreError) -> NotRenewed {
    match e {
        CoreError::InvalidToken | CoreError::TokenExpired => NotRenewed::Ended(e),
        _ => NotRenewed::Kept(e),
    }
}

/// After a change or a re-authentication of `acc`: a client that sent the cookie gets the new one; any other gets the new refresh
/// token in `data`. Refused for a client that sent the cookie and may not use the admin. The change has replaced the old token
/// already, so a question that fails is asked once more; without an answer there is no cookie. After every error the session has ended.
pub async fn rotated(
    s: &AppState,
    (acc, request): (&Caller, &HeaderMap),
    r: &Rotation,
    data: &mut Value,
) -> ApiResult<Extra> {
    if cookie::read(request, cookie::name(&s.services.ctx.public_url)).is_none() {
        data["refresh_token"] = json!(r.refresh_token);
        return Ok(vec![no_store()]);
    }
    let asked = match browser_cookie(s, acc).await {
        Err(e) if !matches!(e, CoreError::ForbiddenBecause(_)) => browser_cookie(s, acc).await,
        answer => answer,
    };
    match asked {
        Ok(cookie) => {
            let set = cookie((&r.refresh_token, r.persistent, r.refresh_secs));
            Ok(vec![no_store(), set])
        }
        Err(e) => {
            tracing::warn!(error = %e, "the change is saved; the browser gets no new refresh cookie");
            s.services.auth.end_browser_session(acc).await;
            Err(e)
        }
    }
}

/// The person and the session of an access token that was just made for a client at the address `ip`. The address counts: a role can
/// be limited to some networks (issue #1173), and an address that is not known is in none of them.
async fn person_of(s: &AppState, access_token: &str, ip: Option<&str>) -> ApiResult<Caller> {
    let ip = ip.map(String::from);
    s.services.auth.authenticate(Some(access_token), ip).await
}

/// What writes the refresh cookie of the browser session `acc` is in, for a person who may use the admin: the one place that writes
/// it. The question comes before there is a writer, so a renewal can ask first and replace the token after it. Without an answer (the
/// database is away) there is no cookie either.
async fn browser_cookie(s: &AppState, acc: &Caller) -> ApiResult<CookieWriter> {
    s.services.auth.panel_allowed(acc).await?;
    let name = cookie::name(&s.services.ctx.public_url);
    Ok(Box::new(move |(token, persistent, secs)| {
        let age = persistent.then_some(secs);
        ("set-cookie", cookie::set(name, token, age))
    }))
}

#[cfg(test)]
#[path = "refresh_tests.rs"]
mod tests;
