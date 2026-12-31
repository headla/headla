//! `/auth` endpoints of the signed-in person: change the password, list and end sessions,
//! and two-factor sign-in. `/auth/2fa` status and setup also answer a person whose role
//! requires two-factor sign-in and who has not set it up yet.

use crate::auth::dto::account::*;
use crate::auth::handlers::refresh;
use crate::http::cookie;
use crate::http::error::ApiResult;
use crate::http::extract::{Auth, JsonBody, OptionalJson, SetupAuth};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue};
use axum::response::Response;
use axum::routing::{delete, get, post};
use axum::Router;
use headla_core::ApiError as CoreError;
use headla_services::SessionAfterSave;
use serde_json::{json, Value};
use std::collections::HashMap;

#[cfg(test)]
#[path = "account_tests.rs"]
mod tests;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/password/change", post(change_password))
        .route("/sessions", get(sessions).delete(end_all))
        .route("/sessions/{id}", delete(end_one))
        .route("/2fa", get(status))
        .route("/2fa/setup", post(setup))
        .route("/2fa/enable", post(enable))
        .route("/2fa/disable", post(disable))
        .route("/2fa/codes", post(new_codes))
}

fn own_id(acc: &headla_core::Caller) -> Result<String, CoreError> {
    acc.user.clone().ok_or_else(CoreError::forbidden)
}

#[utoipa::path(post, path = "/auth/password/change", tag = "auth", request_body = ChangePasswordBody, security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<crate::http::openapi::answers::RenewedOrEnded>, description = "A new access token and a new refresh token (cookie or answer) for this session; every other session is signed out. When renewing this session fails the password is still changed and the answer is `{\"session\": \"ended\"}`: sign in again"), (status = 400, description = "Wrong current password, or the new one does not meet the rules")))]
pub async fn change_password(
    State(s): State<AppState>,
    Auth(acc): Auth,
    headers: HeaderMap,
    JsonBody(b): JsonBody<ChangePasswordBody>,
) -> ApiResult<Reply> {
    let done = s
        .services
        .auth
        .change_password(&acc, &b.current_password, &b.new_password)
        .await?;
    Ok(renewed(&s, (&acc, &headers), done).await)
}

/// The caller's session after a saved change, as the answer gives it (#748): the new access token, with the new refresh token as
/// a cookie (when the request came with one) or in the value; or `"ended"` when renewing it failed or the person may not use the
/// admin any more (issue #1119), with the cookie removed.
pub async fn session_after(
    s: &AppState,
    who: (&headla_core::Caller, &HeaderMap),
    after: SessionAfterSave,
) -> (Value, refresh::Extra) {
    if let SessionAfterSave::Renewed(done) = after {
        let mut data = changed_json(&done);
        if let Ok(extra) = refresh::rotated(s, who, &done.refresh, &mut data).await {
            return (data, extra);
        }
    }
    (
        json!(headla_wire::auth::SESSION_ENDED),
        signed_out(s, who.1),
    )
}

/// The headers of an answer that gives no session: a browser's refresh cookie is removed.
fn signed_out(s: &AppState, headers: &HeaderMap) -> refresh::Extra {
    let name = cookie::name(&s.services.ctx.public_url);
    let mut extra = vec![refresh::no_store()];
    if cookie::read(headers, name).is_some() {
        extra.push(("set-cookie", cookie::clear(name)));
    }
    extra
}

/// The answer of a saved change that renews the caller's session: the new tokens, or `{"session": "ended"}`.
pub async fn renewed(
    s: &AppState,
    who: (&headla_core::Caller, &HeaderMap),
    after: SessionAfterSave,
) -> Reply {
    let (session, extra) = session_after(s, who, after).await;
    let data = if session == headla_wire::auth::SESSION_ENDED {
        json!({ "session": session })
    } else {
        session
    };
    Reply::data(data).with(extra)
}

/// A saved change whose later step failed (`e`): the problem, with `saved: true` and, when the change renewed the caller's
/// session (`after`), the session as its `session` member and the cookie of the renewal (#748, #786).
pub async fn reported(
    s: &AppState,
    who: (&headla_core::Caller, &HeaderMap),
    after: Option<SessionAfterSave>,
    e: CoreError,
) -> Response {
    let mut members = serde_json::Map::new();
    members.insert(headla_wire::auth::SAVED_MEMBER.into(), Value::Bool(true));
    let mut extra = vec![];
    if let Some(after) = after {
        let (session, headers) = session_after(s, who, after).await;
        members.insert("session".into(), session);
        extra = headers;
    }
    let mut response = crate::http::error::ApiError(e).with_members(members);
    append_headers(&mut response, extra);
    response
}

/// Add the `extra` headers to `response`. A name or value that is not valid is left out and logged: never a panic (#786).
fn append_headers(response: &mut Response, extra: Vec<(&'static str, String)>) {
    for (name, value) in extra {
        match (HeaderName::try_from(name), HeaderValue::from_str(&value)) {
            (Ok(n), Ok(v)) => {
                response.headers_mut().append(n, v);
            }
            _ => tracing::warn!(
                header = name,
                "a header of the answer is not valid; left out"
            ),
        }
    }
}

#[utoipa::path(get, path = "/auth/sessions", tag = "auth", security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::List<headla_wire::auth::Session>, description = "The caller's sessions")))]
pub async fn sessions(State(s): State<AppState>, Auth(acc): Auth) -> ApiResult<Reply> {
    let list = s.services.sessions.list_own(&acc).await?;
    Ok(Reply::data(
        list.iter().map(session_json).collect::<Vec<_>>(),
    ))
}

#[utoipa::path(delete, path = "/auth/sessions/{id}", tag = "auth", request_body = Option<ProofBody>, security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 204, description = "Signed out; the body holds the password, or a code, of the person (they authenticate again)"), (status = 400, description = "No or wrong password or code")))]
pub async fn end_one(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
    OptionalJson(b): OptionalJson<ProofBody>,
) -> ApiResult<Reply> {
    let own = own_id(&acc)?;
    s.services
        .sessions
        .end(&own, &id, (&acc, proof_of(&b)))
        .await?;
    Ok(Reply::NoContent)
}

#[utoipa::path(delete, path = "/auth/sessions", tag = "auth", request_body = Option<ProofBody>, security(("bearer" = []), ()), params(("return" = Option<String>, Query, description = "`count`: answer 200 with how many sessions ended")), responses((status = 204, description = "Every session, this one too, is signed out; the body holds the password, or a code, of the person. With `return=count` the answer is 200 and says how many ended (`ended`)"), (status = 200, body = crate::http::openapi::Data<headla_wire::auth::SessionsEnded>, description = "With `return=count`: how many sessions ended (`ended`)"), (status = 400, description = "No or wrong password or code")))]
pub async fn end_all(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Query(ask): Query<HashMap<String, String>>,
    OptionalJson(b): OptionalJson<ProofBody>,
) -> ApiResult<Reply> {
    end_all_of(&s, (&acc, &own_id(&acc)?), (&b, &ask)).await
}

#[utoipa::path(get, path = "/auth/2fa", tag = "auth", security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::auth::TwoFactorStatus>, description = "Whether two-factor sign-in is on or required")))]
pub async fn status(State(s): State<AppState>, SetupAuth(acc): SetupAuth) -> ApiResult<Reply> {
    let st = s.services.two_factor.status(&acc).await?;
    Ok(Reply::data(status_json(&st)))
}

#[utoipa::path(post, path = "/auth/2fa/setup", tag = "auth", security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::auth::Enrollment>, description = "A new secret, its otpauth link and QR code (SVG); it does nothing until confirmed"), (status = 409, description = "Already on")))]
pub async fn setup(State(s): State<AppState>, SetupAuth(acc): SetupAuth) -> ApiResult<Reply> {
    let e = s.services.two_factor.begin(&acc).await?;
    Ok(Reply::data(enrollment_json(&e)))
}

#[utoipa::path(post, path = "/auth/2fa/enable", tag = "auth", request_body = CodeBody, security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<crate::http::openapi::answers::CodesAndSession>, description = "Two-factor sign-in is on; the recovery codes, shown once. Every other session of the person is signed out, and `session` holds a new access token and a new refresh token (cookie or answer) for this one; when renewing it failed, `session` is `\"ended\"`: sign in again"), (status = 400, description = "The code is not right")))]
pub async fn enable(
    State(s): State<AppState>,
    SetupAuth(acc): SetupAuth,
    headers: HeaderMap,
    JsonBody(b): JsonBody<CodeBody>,
) -> ApiResult<Reply> {
    // Every other session of the person ends with the change (#781): the body asks nothing about them (#896).
    let (codes, raise) = s.services.two_factor.enable(&acc, &b.code).await?;
    let renewal = s.services.auth.renew_raised(&acc, raise).await;
    // `session_after` already says `Cache-Control: no-store`, renewed or ended (#889: never twice).
    let (session, extra) =
        session_after(&s, (&acc, &headers), SessionAfterSave::of(&acc, renewal)).await;
    let mut data = codes_json(&codes);
    data["session"] = session;
    Ok(Reply::data(data).with(extra))
}

#[utoipa::path(post, path = "/auth/2fa/disable", tag = "auth", request_body = headla_wire::auth::Proof, security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<crate::http::openapi::answers::RenewedOrEnded>, description = "Two-factor sign-in is off; every other session of the person is signed out, and this one gets a new access token and a new refresh token (cookie or answer). When renewing this session failed, `{\"session\": \"ended\"}`: sign in again"), (status = 409, description = "A role requires it")))]
pub async fn disable(
    State(s): State<AppState>,
    Auth(acc): Auth,
    headers: HeaderMap,
    JsonBody(b): JsonBody<headla_wire::auth::Proof>,
) -> ApiResult<Reply> {
    // Every other session of the person ends with the change (#781): the body asks nothing about them (#896).
    let raise = s
        .services
        .two_factor
        .disable(&acc, &b.password, &b.code)
        .await?;
    let renewal = s.services.auth.renew_raised(&acc, raise).await;
    Ok(renewed(&s, (&acc, &headers), SessionAfterSave::of(&acc, renewal)).await)
}

/// After a two-factor change the person proved: end their other sessions when they asked, and answer `data` with a new
/// refresh token (cookie or answer), since the change raised the token version. The change is saved, so `data` (new recovery codes,
/// shown once) is answered also when the person may not use the admin any more: then without the cookie (issue #1119).
async fn after_proof(
    s: &AppState,
    acc: &headla_core::Caller,
    (headers, end_others): (&HeaderMap, bool),
    mut data: Value,
) -> ApiResult<Reply> {
    if end_others {
        s.services.sessions.end_others(acc).await?;
    }
    let rotation = s.services.auth.rotate_session(acc).await?;
    let extra = refresh::rotated(s, (acc, headers), &rotation, &mut data)
        .await
        .unwrap_or_else(|_| signed_out(s, headers));
    Ok(Reply::data(data).with(extra))
}

#[utoipa::path(post, path = "/auth/2fa/codes", tag = "auth", request_body = CodesBody, security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::auth::RecoveryCodes>, description = "Ten new recovery codes, shown once; the old ones stop working; a new refresh token (cookie or answer)")))]
pub async fn new_codes(
    State(s): State<AppState>,
    Auth(acc): Auth,
    headers: HeaderMap,
    JsonBody(b): JsonBody<CodesBody>,
) -> ApiResult<Reply> {
    let codes = s
        .services
        .two_factor
        .new_codes(&acc, &b.proof.password, &b.proof.code)
        .await?;
    let data = codes_json(&codes);
    after_proof(&s, &acc, (&headers, b.end_other_sessions), data).await
}
