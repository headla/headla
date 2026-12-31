//! `/auth/email/change` and `/auth/email/confirm`: changing your email address in two steps. The
//! change asks for the password again (and a code when two-factor sign-in is on) and only keeps
//! the new address pending; the link sent to the new address applies it (OWASP Authentication
//! Cheat Sheet, "Changing A User's Registered Email Address"; ASVS 5.0.0 V7.5.1).

use crate::auth::dto::account::{ConfirmEmailBody, EmailChangeBody};
use crate::http::error::ApiResult;
use crate::http::extract::{Auth, ClientOrigin, JsonBody};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use axum::extract::State;
use axum::routing::post;
use axum::Router;
use headla_services::Proof;
use headla_wire::auth::{EmailChanged, PendingEmail};
use serde_json::Value;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/email/change", post(change))
        .route("/email/confirm", post(confirm))
}

#[utoipa::path(post, path = "/auth/email/change", tag = "auth", request_body = EmailChangeBody, security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::auth::PendingEmail>, description = "A confirmation link was queued for the new address and a notice for the old one; the address changes when the link is used"), (status = 400, description = "Not a valid address, or a wrong password or code"), (status = 409, description = "Email is not set up")))]
pub async fn change(
    State(s): State<AppState>,
    Auth(acc): Auth,
    JsonBody(b): JsonBody<EmailChangeBody>,
) -> ApiResult<Reply> {
    let proof = Proof {
        password: &b.password,
        code: &b.code,
    };
    let to = s
        .services
        .account
        .request_email_change(&acc, &b.new_email, proof)
        .await?;
    let shape = PendingEmail { pending_email: to };
    Ok(Reply::data(
        serde_json::to_value(shape).unwrap_or(Value::Null),
    ))
}

#[utoipa::path(post, path = "/auth/email/confirm", tag = "auth", request_body = ConfirmEmailBody, responses((status = 200, body = crate::http::openapi::Data<headla_wire::auth::EmailChanged>, description = "The address is changed"), (status = 401, description = "The link is not valid, expired or used")))]
pub async fn confirm(
    State(s): State<AppState>,
    ClientOrigin(from): ClientOrigin,
    JsonBody(b): JsonBody<ConfirmEmailBody>,
) -> ApiResult<Reply> {
    let email = s
        .services
        .account
        .confirm_email_change(&b.token, from)
        .await?;
    let shape = EmailChanged { email };
    Ok(Reply::data(
        serde_json::to_value(shape).unwrap_or(Value::Null),
    ))
}
