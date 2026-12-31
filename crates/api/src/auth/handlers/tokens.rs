//! `/tokens`: API tokens for apps and scripts. List, make (the secret is in the
//! answer once) and revoke.

use crate::auth::dto::tokens::{token_json, NewTokenBody};
use crate::http::prelude::*;
use axum::routing::get;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create))
        .route("/{id}", axum::routing::delete(revoke))
}

#[utoipa::path(get, path = "/tokens", tag = "tokens", security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::List<headla_wire::tokens::ApiToken>, description = "Every API token, newest first, with its status and last use (never the secret)")))]
pub async fn list(State(s): State<AppState>, Auth(acc): Auth) -> ApiResult<Reply> {
    let tokens = s.services.api_tokens.list(&acc).await?;
    Ok(Reply::data(
        tokens
            .iter()
            .map(|t| token_json(t, None))
            .collect::<Vec<_>>(),
    ))
}

#[utoipa::path(post, path = "/tokens", tag = "tokens", request_body = NewTokenBody, security(("bearer" = []), ()), responses((status = 201, body = crate::http::openapi::Data<headla_wire::tokens::ApiToken>, description = "The new token, with its secret (shown only this once)"), (status = 400, description = "Invalid name, role or end (application/problem+json)")))]
pub async fn create(
    State(s): State<AppState>,
    Auth(acc): Auth,
    JsonBody(b): JsonBody<NewTokenBody>,
) -> ApiResult<Reply> {
    let made = s
        .services
        .api_tokens
        .create(&b.name, &b.role, b.expires.as_deref(), &acc)
        .await?;
    let body = serde_json::json!({ "data": token_json(&made.token, Some(&made.secret)) });
    Ok(Reply::Raw(StatusCode::CREATED, body))
}

#[utoipa::path(delete, path = "/tokens/{id}", tag = "tokens", security(("bearer" = []), ()), params(("id" = String, Path)), responses((status = 204, description = "Revoked")))]
pub async fn revoke(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    s.services.api_tokens.revoke(&id, &acc).await?;
    Ok(Reply::NoContent)
}
