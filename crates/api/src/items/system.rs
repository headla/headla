//! `/items` and `/export` answer for the collections of the project only: a system collection (`files`, `users`, …) is refused before its
//! handler runs, with a 404 that names the route that reads and changes it (issue #1378, and #1436 for the export).

use crate::http::error::ApiError;
use axum::extract::{Path, Request};
use axum::middleware::Next;
use axum::response::Response;
use headla_core::model::system::items_refusal;
use std::collections::HashMap;

/// Refuse the request when the collection its path names is a system collection.
pub async fn refuse_system(
    Path(named): Path<HashMap<String, String>>,
    req: Request,
    next: Next,
) -> Result<Response, ApiError> {
    match named.get("collection").and_then(|c| items_refusal(c)) {
        Some(refused) => Err(ApiError(refused)),
        None => Ok(next.run(req).await),
    }
}
