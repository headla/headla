//! `GET /files/export` (issue #1436): what is known about the files the filter and the search find, as one file. It is the export of a
//! collection of the project (`/export/{collection}`), at the address of the files. The key of a file is a number, so `export` is never one.

use crate::http::error::ApiResult;
use crate::http::extract::{Auth, ExportQuery, RawQuery};
use crate::http::state::AppState;
use crate::items::export::exported;
use axum::extract::State;
use axum::response::Response;
use axum::{routing::get, Router};
use headla_core::files::COLLECTION;

pub fn routes() -> Router<AppState> {
    Router::new().route("/files/export", get(export))
}

#[utoipa::path(get, path = "/files/export", tag = "files", security(("bearer" = []), ()), params(crate::http::openapi::ExportQueryParams),
    responses((status = 200, body = String, content_type = "text/csv", description = "The metadata of every file the filter and the search find, as the caller may read it, in the order of `sort`")))]
pub async fn export(
    State(s): State<AppState>,
    Auth(acc): Auth,
    ExportQuery(q): ExportQuery,
    RawQuery(pairs): RawQuery,
) -> ApiResult<Response> {
    exported(&s, COLLECTION, (&q, &pairs), &acc).await
}
