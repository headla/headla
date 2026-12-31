//! `/settings`: read and change the settings, and send a test email.

use super::dto::settings_json;
use crate::http::error::ApiResult;
use crate::http::extract::{Auth, JsonBody};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use axum::extract::State;
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::Router;
use headla_core::Caller;
use headla_services::Visible;
use headla_wire::settings::{TestMail, TestMailQueued};
use serde_json::json;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(read).patch(update))
        .route("/mail/test", post(send_test))
}

/// The settings `acc` may see, and the warning about the server secret when they may know of it.
async fn answer(s: &AppState, acc: &Caller, visible: &Visible) -> Reply {
    let warning = s.services.settings.secret_warning(acc).await;
    Reply::data(settings_json(visible, warning))
}

#[utoipa::path(get, path = "/settings", tag = "settings", security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::settings::Settings>, description = "The settings you may read: the public ones (project name, default language, sign-in picture) also without signing in; the others with a select grant on headla:settings. `secret_warning` is there only when the server secret is kept in the database of a server that other machines can reach, for a signed-in caller whose grant has no column list")))]
pub async fn read(State(s): State<AppState>, Auth(acc): Auth) -> ApiResult<Reply> {
    let visible = s.services.settings.get(&acc).await?;
    Ok(answer(&s, &acc, &visible).await)
}

#[utoipa::path(patch, path = "/settings", tag = "settings", request_body = crate::http::openapi::Object, security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::settings::Settings>, description = "The changed settings"), (status = 400, description = "Invalid settings, field by field (application/problem+json)"), (status = 403, description = "The caller may not change one of these settings, and nothing was saved: the mail server and the from address (`smtp_*`, `mail_from`) are changed by an administrator only, a value that is sent as it is counts as no change")))]
pub async fn update(
    State(s): State<AppState>,
    Auth(acc): Auth,
    JsonBody(body): JsonBody<serde_json::Value>,
) -> ApiResult<Reply> {
    let patch = crate::settings::dto::patch_of(&body)?;
    let visible = s.services.settings.update(&patch, &acc).await?;
    Ok(answer(&s, &acc, &visible).await)
}

#[utoipa::path(post, path = "/settings/mail/test", tag = "settings", request_body = TestMail, security(("bearer" = []), ()), responses((status = 202, body = crate::http::openapi::Data<headla_wire::settings::TestMailQueued>, description = "A test email was queued; a worker sends it (see the Jobs page if it fails)"), (status = 409, description = "Email is not set up")))]
pub async fn send_test(
    State(s): State<AppState>,
    Auth(acc): Auth,
    JsonBody(b): JsonBody<TestMail>,
) -> ApiResult<Reply> {
    let to = match b.to.filter(|t| !t.trim().is_empty()) {
        Some(to) => to,
        None => own_address(&s, &acc).await?,
    };
    s.services.settings.send_test(&to, &acc).await?;
    Ok(Reply::Raw(
        StatusCode::ACCEPTED,
        json!({"data": TestMailQueued { queued: true, to: to.trim().to_string() }}),
    ))
}

/// The email address of the signed-in person.
async fn own_address(s: &AppState, acc: &Caller) -> ApiResult<String> {
    let id = acc
        .user
        .clone()
        .ok_or_else(headla_core::ApiError::forbidden)?;
    Ok(s.services.users.get(&id, acc).await?.user.email)
}
