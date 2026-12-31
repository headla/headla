//! `/auth/methods` and `/auth/{method}/start`, `/callback` and `/enrol`: the sign-in methods through one set of
//! routes. The credentials method answers `start` like `/auth/login`, which stays as its alias; a method that
//! sends the person away would answer `start` with the address and `callback` with the tokens; `enrol` sets a
//! method up for the signed-in person. No identity is needed to list the methods or to start one.

use crate::auth::handlers::sign_in::signed_in;
use crate::http::cookie;
use crate::http::error::ApiError;
use crate::http::extract::{ClientOrigin, RawQuery};
use crate::http::prelude::*;
use axum::routing::{get, post};
use headla_wire::auth::Method;
use serde_json::Value;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/methods", get(list))
        .route("/{method}/start", post(start))
        .route("/{method}/callback", get(callback_get).post(callback_post))
        .route("/{method}/enrol", post(enrol))
}

#[utoipa::path(get, path = "/auth/methods", tag = "auth", responses((status = 200, body = crate::http::openapi::List<headla_wire::auth::Method>, description = "The sign-in methods: id, label, description, icon and flow (credentials, redirect, challenge or email_link)")))]
pub async fn list(State(s): State<AppState>) -> Reply {
    let methods: Vec<Method> = s
        .services
        .auth
        .methods()
        .await
        .into_iter()
        .map(|m| Method {
            id: m.id.to_string(),
            label: m.label.to_string(),
            description: m.description.to_string(),
            icon: m.icon.to_string(),
            flow: m.flow.to_string(),
        })
        .collect();
    Reply::data(serde_json::to_value(methods).unwrap_or(Value::Null))
}

#[utoipa::path(post, path = "/auth/{method}/start", tag = "auth", request_body = crate::http::openapi::Object, params(("method" = String, Path, description = "The id of the sign-in method")), responses((status = 200, body = crate::http::openapi::Data<crate::http::openapi::answers::SignedInOrSent>, description = "An access token, as `/auth/login` answers"), (status = 401, description = "Incorrect credentials, or SECOND_FACTOR_REQUIRED / INVALID_SECOND_FACTOR (application/problem+json)"), (status = 403, description = "With `session: cookie`: the person's roles do not let them use the admin; without it they sign in to the API (application/problem+json)"), (status = 404, description = "There is no such method that starts with credentials")))]
pub async fn start(
    State(s): State<AppState>,
    Path(method): Path<String>,
    ClientOrigin(from): ClientOrigin,
    headers: HeaderMap,
    JsonBody(b): JsonBody<Value>,
) -> ApiResult<Reply> {
    if s.services.auth.is_provider(&method) {
        return crate::auth::handlers::providers::start(&s, &method, Some(b)).await;
    }
    let cookie_mode = b["session"].as_str() == Some("cookie");
    if cookie_mode {
        cookie::check_csrf(&headers)?;
    }
    let otp = b["otp"].as_str();
    let remember = b["remember"].as_bool().unwrap_or(true);
    let ip = from.ip.clone();
    let t = s
        .services
        .auth
        .sign_in_with_method(&method, &b, (otp, remember), from)
        .await?;
    signed_in(&s, &headers, cookie_mode, &t, ip.as_deref()).await
}

/// Finish a method at its callback: the same for `GET` (a redirect back) and `POST` (a form).
async fn callback(
    s: AppState,
    method: String,
    from: headla_services::Origin,
    b: Value,
) -> ApiResult<Reply> {
    let otp = b["otp"].as_str();
    let remember = b["remember"].as_bool().unwrap_or(true);
    let t = s
        .services
        .auth
        .complete_with_method(&method, &b, (otp, remember), from)
        .await?;
    let (body, extra) = crate::auth::handlers::refresh::in_answer(&t);
    Ok(Reply::data(body).with(extra))
}

#[utoipa::path(get, path = "/auth/{method}/callback", tag = "auth", params(("method" = String, Path, description = "The id of the sign-in method"), crate::auth::dto::callback::CallbackQueryParams), responses((status = 200, body = crate::http::openapi::Data<headla_wire::auth::AccessToken>, description = "An access token, for a method that sends the person away and takes them back"), (status = 303, description = "A provider's sign-in is finished: the browser is sent back to the admin"), (status = 404, description = "The method has no callback")))]
pub async fn callback_get(
    State(s): State<AppState>,
    Path(method): Path<String>,
    ClientOrigin(from): ClientOrigin,
    headers: HeaderMap,
    RawQuery(query): RawQuery,
) -> ApiResult<Reply> {
    if s.services.auth.is_provider(&method) {
        let to = crate::auth::handlers::providers::callback(&s, &method, from, &headers, &query);
        return to.await;
    }
    callback(s, method, from, Value::Null).await
}

#[utoipa::path(post, path = "/auth/{method}/callback", tag = "auth", request_body = crate::http::openapi::Object, params(("method" = String, Path, description = "The id of the sign-in method")), responses((status = 200, body = crate::http::openapi::Data<headla_wire::auth::AccessToken>, description = "An access token, for a method that is answered with a form"), (status = 404, description = "The method has no callback")))]
pub async fn callback_post(
    State(s): State<AppState>,
    Path(method): Path<String>,
    ClientOrigin(from): ClientOrigin,
    JsonBody(b): JsonBody<Value>,
) -> ApiResult<Reply> {
    callback(s, method, from, b).await
}

#[utoipa::path(post, path = "/auth/{method}/enrol", tag = "auth", request_body = crate::http::openapi::Object, security(("bearer" = []), ()), params(("method" = String, Path, description = "The id of the sign-in method")), responses((status = 200, body = crate::http::openapi::Data<headla_wire::auth::Enrolled>, description = "The method was set up for the signed-in person"), (status = 403, description = "Not signed in"), (status = 404, description = "The method cannot be set up this way")))]
pub async fn enrol(
    State(s): State<AppState>,
    Path(method): Path<String>,
    Auth(acc): Auth,
    JsonBody(b): JsonBody<Value>,
) -> ApiResult<Reply> {
    s.services
        .auth
        .enrol_method(&method, &b, &acc)
        .await
        .map_err(ApiError)?;
    let done = headla_wire::auth::Enrolled { enrolled: true };
    Ok(Reply::data(
        serde_json::to_value(done).unwrap_or(Value::Null),
    ))
}
