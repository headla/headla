//! `GET /export/{collection}` (issue #525): the items the filter and the search find, as a file (`format=csv`),
//! sent while they are read, so a large export starts at once and its memory does not grow with its size.

use crate::http::error::ApiResult;
use crate::http::extract::{Auth, ExportQuery, RawQuery};
use crate::http::state::AppState;
use axum::body::Body;
use axum::extract::{Path, State};
use axum::http::{header, HeaderValue};
use axum::response::Response;
use axum::{routing::get, Router};
use headla_core::files::name;
use headla_core::{Caller, Query};

/// `/export/{collection}`: beside `/items`, not under it, so it never takes the place of an item whose key is `export`
/// (`/items/{collection}/{id}`).
pub fn routes() -> Router<AppState> {
    Router::new().route("/export/{collection}", get(export))
}

/// The value of `format=` (CSV when left out).
fn format_of(pairs: &[(String, String)]) -> &str {
    pairs
        .iter()
        .find(|(k, _)| k == "format")
        .map_or("csv", |(_, v)| v.as_str())
}

#[utoipa::path(get, path = "/export/{collection}", tag = "items", security(("bearer" = []), ()),
    params(("collection" = String, Path), crate::http::openapi::ExportQueryParams),
    responses((status = 200, body = String, content_type = "text/csv", description = "Every item the filter and the search find, as the caller may read them, in the order of `sort`")))]
pub async fn export(
    State(s): State<AppState>,
    Auth(acc): Auth,
    ExportQuery(q): ExportQuery,
    RawQuery(pairs): RawQuery,
    Path(coll): Path<String>,
) -> ApiResult<Response> {
    exported(&s, &coll, (&q, &pairs), &acc).await
}

/// The export of a collection of the project, or of the files (`/files/export`), as the answer to a request.
pub(crate) async fn exported(
    s: &AppState,
    coll: &str,
    (q, pairs): (&Query, &[(String, String)]),
    acc: &Caller,
) -> ApiResult<Response> {
    let made = s
        .services
        .items
        .export(coll, q, acc, format_of(pairs))
        .await?;
    let mut response = Response::new(Body::from_stream(made.body));
    let headers = response.headers_mut();
    let set = [
        (header::CONTENT_TYPE, made.media_type.to_string()),
        (
            header::CONTENT_DISPOSITION,
            name::disposition(false, &made.file_name),
        ),
        (header::CACHE_CONTROL, "private, no-store".to_string()),
        (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()),
    ];
    for (key, value) in set {
        if let Ok(v) = HeaderValue::from_str(&value) {
            headers.insert(key, v);
        }
    }
    Ok(response)
}
