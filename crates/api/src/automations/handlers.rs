//! `/webhooks`: the webhooks of the project. List, make (the key is in the answer once), read, change, delete, renew the key, send a
//! test delivery and list the latest deliveries. Every route needs a grant on `headla:webhooks` (administrators have it).

use crate::automations::dto::{delivery_json, patch_of, webhook_json, WebhookBody};
use crate::http::prelude::*;
use axum::routing::{get, post};
use serde_json::json;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", get(read).patch(update).delete(remove))
        .route("/{id}/secret", post(renew_secret))
        .route("/{id}/test", post(send_test))
        .route("/{id}/deliveries", get(deliveries))
}

#[utoipa::path(get, path = "/webhooks", tag = "webhooks", security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::List<headla_wire::automations::Webhook>, description = "Every webhook, newest first (never the signing key)")))]
pub async fn list(State(s): State<AppState>, Auth(acc): Auth) -> ApiResult<Reply> {
    let hooks = s.services.webhooks.list(&acc).await?;
    Ok(Reply::data(
        hooks
            .iter()
            .map(|w| webhook_json(w, None))
            .collect::<Vec<_>>(),
    ))
}

#[utoipa::path(post, path = "/webhooks", tag = "webhooks", request_body = WebhookBody, security(("bearer" = []), ()), responses((status = 201, body = crate::http::openapi::Data<headla_wire::automations::Webhook>, description = "The new webhook, with its signing key (shown only this once)"), (status = 400, description = "A field is not valid: the problem lists each field with its reason (application/problem+json)")))]
pub async fn create(
    State(s): State<AppState>,
    Auth(acc): Auth,
    JsonBody(b): JsonBody<WebhookBody>,
) -> ApiResult<Reply> {
    let made = s.services.webhooks.create(&patch_of(b), &acc).await?;
    let body = json!({ "data": webhook_json(&made.webhook, Some(&made.secret)) });
    Ok(Reply::Raw(StatusCode::CREATED, body))
}

#[utoipa::path(get, path = "/webhooks/{id}", tag = "webhooks", security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 200, body = crate::http::openapi::Data<headla_wire::automations::Webhook>, description = "One webhook"), (status = 404, description = "No such webhook")))]
pub async fn read(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    Ok(Reply::data(webhook_json(
        &s.services.webhooks.get(&id, &acc).await?,
        None,
    )))
}

#[utoipa::path(patch, path = "/webhooks/{id}", tag = "webhooks", request_body = WebhookBody, security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 200, body = crate::http::openapi::Data<headla_wire::automations::Webhook>, description = "The webhook after the change"), (status = 400, description = "A field is not valid"), (status = 404, description = "No such webhook")))]
pub async fn update(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
    JsonBody(b): JsonBody<WebhookBody>,
) -> ApiResult<Reply> {
    let hook = s.services.webhooks.update(&id, &patch_of(b), &acc).await?;
    Ok(Reply::data(webhook_json(&hook, None)))
}

#[utoipa::path(delete, path = "/webhooks/{id}", tag = "webhooks", security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 204, description = "Deleted, with its deliveries"), (status = 404, description = "No such webhook")))]
pub async fn remove(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    s.services.webhooks.delete(&id, &acc).await?;
    Ok(Reply::NoContent)
}

#[utoipa::path(post, path = "/webhooks/{id}/secret", tag = "webhooks", security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 200, body = crate::http::openapi::Data<headla_wire::automations::Webhook>, description = "The webhook with a new signing key (shown only this once); the old key stops working"), (status = 404, description = "No such webhook")))]
pub async fn renew_secret(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    let renewed = s.services.webhooks.renew_secret(&id, &acc).await?;
    Ok(Reply::data(webhook_json(
        &renewed.webhook,
        Some(&renewed.secret),
    )))
}

#[utoipa::path(post, path = "/webhooks/{id}/test", tag = "webhooks", security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 200, body = crate::http::openapi::Data<headla_wire::automations::Delivery>, description = "A signed test delivery was sent now, with no retry; the answer is the record of the attempt (its status says whether the receiver answered)"), (status = 404, description = "No such webhook")))]
pub async fn send_test(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    Ok(Reply::data(delivery_json(
        &s.services.webhooks.send_test(&id, &acc).await?,
    )))
}

#[utoipa::path(get, path = "/webhooks/{id}/deliveries", tag = "webhooks", security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 200, body = crate::http::openapi::List<headla_wire::automations::Delivery>, description = "The latest attempts to deliver (at most 100), newest first, with their status"), (status = 404, description = "No such webhook")))]
pub async fn deliveries(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    let list = s.services.webhooks.deliveries(&id, &acc).await?;
    Ok(Reply::data(
        list.iter().map(delivery_json).collect::<Vec<_>>(),
    ))
}
