//! A query parameter with one value is given once (issue #1520): the one check every API route goes through, before any reader of the
//! query, so no route decides for itself which of two values counts. The rule is [`headla_core::refuse_repeated`].

use crate::http::error::ApiError;
use crate::http::extract::pairs;
use axum::extract::Request;
use axum::middleware::Next;
use axum::response::Response;

pub async fn given_once(req: Request, next: Next) -> Result<Response, ApiError> {
    headla_core::refuse_repeated(&pairs(req.uri().query().unwrap_or("")))?;
    Ok(next.run(req).await)
}
