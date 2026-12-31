//! `/auth/login`, `/auth/refresh`, `/auth/logout`: no identity needed.

use crate::auth::dto::recovery::{ForgotBody, SetPasswordBody, FORGOT_ANSWER};
use crate::auth::handlers::account;
use crate::auth::handlers::refresh::{self, NotRenewed};
use crate::http::cookie;
use crate::http::error::{ApiError, ApiResult};
use crate::http::extract::{ClientOrigin, JsonBody};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use crate::settings::dto::{LoginBody, RefreshBody};
use axum::extract::State;
use axum::http::{header, HeaderMap, HeaderValue, StatusCode};
use axum::response::{IntoResponse, Response};
use axum::routing::post;
use axum::Router;
use headla_services::SignInRequest;
use headla_wire::auth::Message;
use serde_json::Value;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/login", post(login))
        .route("/refresh", post(refresh))
        .route("/logout", post(logout))
        .route("/password/forgot", post(forgot))
        .route("/password/set", post(set_password))
        .merge(account::routes())
        .merge(crate::auth::handlers::email::routes())
        .merge(crate::auth::handlers::methods::routes())
        .merge(crate::auth::handlers::identities::routes())
        .merge(crate::auth::handlers::provider_settings::routes())
}

/// An error answer that also removes the refresh cookie (the cookie is no use any more).
fn failed_and_cleared(e: headla_core::ApiError, name: cookie::Name) -> Response {
    let mut response = ApiError(e).into_response();
    if let Ok(v) = HeaderValue::from_str(&cookie::clear(name)) {
        response.headers_mut().append(header::SET_COOKIE, v);
    }
    response
}

#[utoipa::path(post, path = "/auth/login", tag = "auth", request_body = LoginBody, responses((status = 200, body = crate::http::openapi::Data<headla_wire::auth::AccessToken>, description = "An access token; the refresh token in a cookie (`session: cookie`) or in the answer"), (status = 401, description = "Incorrect email or password, or SECOND_FACTOR_REQUIRED / INVALID_SECOND_FACTOR for an account with two-factor sign-in (application/problem+json)"), (status = 403, description = "With `session: cookie`: the person's roles do not let them use the admin; without it they sign in to the API (application/problem+json)")))]
pub async fn login(
    State(s): State<AppState>,
    ClientOrigin(from): ClientOrigin,
    headers: HeaderMap,
    JsonBody(b): JsonBody<LoginBody>,
) -> ApiResult<Reply> {
    let cookie_mode = b.session.as_deref() == Some("cookie");
    if cookie_mode {
        cookie::check_csrf(&headers)?;
    }
    let request = SignInRequest {
        email: &b.email,
        password: &b.password,
        otp: b.otp.as_deref(),
        remember: b.remember.unwrap_or(true),
    };
    let ip = from.ip.clone();
    let t = s.services.auth.sign_in(request, from).await?;
    signed_in(&s, &headers, cookie_mode, &t, ip.as_deref()).await
}

/// The answer of a sign-in: the tokens, for a browser with the refresh cookie (see [`browser_signed_in`]).
pub(super) async fn signed_in(
    s: &AppState,
    headers: &HeaderMap,
    cookie_mode: bool,
    t: &headla_services::Tokens,
    ip: Option<&str>,
) -> ApiResult<Reply> {
    let (body, extra) = if cookie_mode {
        browser_signed_in(s, headers, t, ip).await?
    } else {
        refresh::in_answer(t)
    };
    Ok(Reply::data(body).with(extra))
}

/// What a browser gets for a sign-in: the access token and the refresh cookie, and the end of the session the browser had (signing
/// in again from the same browser ends it: ASVS 5.0.0 V7.2.4). A person who may not use the admin is refused (issue #1119), and the
/// session the browser had stays, as after any sign-in that fails. `ip` is the address the sign-in came from.
pub(super) async fn browser_signed_in(
    s: &AppState,
    headers: &HeaderMap,
    t: &headla_services::Tokens,
    ip: Option<&str>,
) -> Result<(Value, refresh::Extra), headla_core::ApiError> {
    let given = refresh::in_browser(s, t, ip).await?;
    let name = cookie::name(&s.services.ctx.public_url);
    if let Some(old) = cookie::read(headers, name) {
        let _ = s.services.auth.logout(&old).await;
    }
    Ok(given)
}

#[utoipa::path(post, path = "/auth/refresh", tag = "auth", request_body = RefreshBody, responses((status = 200, body = crate::http::openapi::Data<headla_wire::auth::AccessToken>, description = "New tokens (the new refresh token replaces the cookie, or is in the answer for a client that sent one in the body)"), (status = 429, description = "Too many refresh tokens that are not known from this address; the cookie is kept (application/problem+json)"), (status = 403, description = "A role of the person may not be used from this address: the session and the cookie stay, and the token works again from an allowed address. Or, with the cookie, the person may no longer use the admin: the session has ended and the cookie is removed (application/problem+json)")))]
pub async fn refresh(
    State(s): State<AppState>,
    ClientOrigin(from): ClientOrigin,
    headers: HeaderMap,
    JsonBody(b): JsonBody<RefreshBody>,
) -> Response {
    let name = cookie::name(&s.services.ctx.public_url);
    let (token, cookie_mode) = match (b.refresh_token.is_empty(), cookie::read(&headers, name)) {
        (false, _) => (b.refresh_token, false),
        (true, Some(c)) => (c, true),
        (true, None) => {
            return unlooked(
                &s,
                from.ip.as_deref(),
                headla_core::ApiError::invalid_token(),
            )
            .await
        }
    };
    if let Some(Err(e)) = cookie_mode.then(|| cookie::check_csrf(&headers)) {
        return unlooked(&s, from.ip.as_deref(), e).await;
    }
    // Before the token is read: a locked address is refused for every token, and its cookie stays (issue #627).
    let gate = match s.services.auth.renewal_gate(from.ip.as_deref()).await {
        Ok(gate) => gate,
        Err(e) => return ApiError(e).into_response(),
    };
    if !cookie_mode {
        let answer = gate.refresh(&token).await;
        return match answer.map(|t| refresh::in_answer(&t)) {
            Ok((body, extra)) => Reply::data(body).with(extra).into_response(),
            Err(e) => ApiError(e).into_response(),
        };
    }
    // The web admin: a cookie a renewal of this browser replaced a moment ago still gives an access token (issue #418).
    let agent = headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok());
    match refresh::renewed(&s, gate, (&token, agent)).await {
        Ok((body, extra)) => Reply::data(body).with(extra).into_response(),
        Err(NotRenewed::Ended(e)) => failed_and_cleared(e, name),
        Err(NotRenewed::Kept(e)) => ApiError(e).into_response(),
    }
}

#[utoipa::path(post, path = "/auth/logout", tag = "auth", request_body = RefreshBody, responses((status = 204, description = "Signed out; for the cookie the cookie is removed and `Clear-Site-Data: \"storage\"` is sent"), (status = 429, description = "Too many refresh tokens that are not known from this address; a browser is still signed out: the cookie is removed and `Clear-Site-Data: \"storage\"` is sent (application/problem+json)")))]
pub async fn logout(
    State(s): State<AppState>,
    ClientOrigin(from): ClientOrigin,
    headers: HeaderMap,
    JsonBody(b): JsonBody<RefreshBody>,
) -> Response {
    let auth = &s.services.auth;
    let name = cookie::name(&s.services.ctx.public_url);
    let browser = b.refresh_token.is_empty();
    let token = match browser {
        false => Some(b.refresh_token),
        true => cookie::check_csrf(&headers)
            .ok()
            .and_then(|()| cookie::read(&headers, name)),
    };
    // A browser with no cookie, or one that fails the cross-site check, looks nothing up and takes no attempt (#831).
    let Some(token) = token else {
        if let Err(e) = auth.renewal_refused(from.ip.as_deref()).await {
            return locked_logout(e, &headers, browser, name);
        }
        return match cookie::check_csrf(&headers) {
            Err(e) => ApiError(e).into_response(),
            Ok(()) => Reply::NoContent.with(gone(name)).into_response(),
        };
    };
    // Before the token is read (issue #627).
    let out = match auth.renewal_gate(from.ip.as_deref()).await {
        Ok(gate) => gate.logout(&token).await,
        Err(e) => return locked_logout(e, &headers, browser, name),
    };
    match (browser, out) {
        (true, _) => Reply::NoContent.with(gone(name)).into_response(),
        (false, Ok(())) => Reply::NoContent.into_response(),
        (false, Err(e)) => ApiError(e).into_response(),
    }
}

/// The answer to a renewal that looks no token up (none was sent, or the cookie failed the cross-site check): "too many
/// attempts" while the address is locked, as for every renewal from it, else `e`. It takes no attempt, so it never locks a
/// shared address by itself (issue #831); a real renewal from the address may still lock it during its own look-up.
async fn unlooked(s: &AppState, ip: Option<&str>, e: headla_core::ApiError) -> Response {
    let refused = s.services.auth.renewal_refused(ip).await;
    ApiError(refused.err().unwrap_or(e)).into_response()
}

/// The headers that sign a browser out: no cookie and an empty browser store.
fn gone(name: cookie::Name) -> Vec<(&'static str, String)> {
    vec![
        refresh::no_store(),
        ("set-cookie", cookie::clear(name)),
        ("clear-site-data", "\"storage\"".into()),
    ]
}

/// A sign-out from a locked address: "too many attempts", and its session is not looked up (it ends by its idle time). A
/// browser (no token in the body, the CSRF header sent) is still signed out: the answer removes the cookie and the store.
fn locked_logout(
    e: headla_core::ApiError,
    headers: &HeaderMap,
    browser: bool,
    name: cookie::Name,
) -> Response {
    let mut response = ApiError(e).into_response();
    if !browser || cookie::check_csrf(headers).is_err() {
        return response;
    }
    for (header, value) in gone(name) {
        if let Ok(v) = HeaderValue::from_str(&value) {
            response.headers_mut().append(header, v);
        }
    }
    response
}

#[utoipa::path(post, path = "/auth/password/forgot", tag = "auth", request_body = ForgotBody, responses((status = 202, body = crate::http::openapi::Data<headla_wire::auth::Message>, description = "The same answer for every address: if an account exists, a reset link was queued"), (status = 429, description = "Too many requests (application/problem+json)")))]
pub async fn forgot(
    State(s): State<AppState>,
    ClientOrigin(from): ClientOrigin,
    JsonBody(b): JsonBody<ForgotBody>,
) -> ApiResult<Reply> {
    s.services.auth.request_reset(&b.email, from).await?;
    let message = Message {
        message: FORGOT_ANSWER.to_string(),
    };
    let body = serde_json::json!({ "data": message });
    Ok(Reply::Raw(StatusCode::ACCEPTED, body))
}

#[utoipa::path(post, path = "/auth/password/set", tag = "auth", request_body = SetPasswordBody, responses((status = 204, description = "The password is set; sign in with it"), (status = 400, description = "The password does not meet the rules"), (status = 401, description = "The link is not valid, expired or used")))]
pub async fn set_password(
    State(s): State<AppState>,
    ClientOrigin(from): ClientOrigin,
    JsonBody(b): JsonBody<SetPasswordBody>,
) -> ApiResult<Reply> {
    s.services
        .auth
        .set_password(&b.token, &b.password, from)
        .await?;
    Ok(Reply::NoContent)
}
