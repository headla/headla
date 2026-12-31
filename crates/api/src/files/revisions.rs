//! The versions of a file over HTTP (issue #1436), under `/files/{id}/revisions`: list, one and restore, with the rules of the versions of an
//! item (`items/revisions.rs`). A version is what was known about the file (its title, name, description and the fields the project added);
//! the bytes never change.

use crate::http::error::ApiResult;
use crate::http::extract::{parse_id, Auth, ItemQuery};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use crate::items::revisions::{one_version, version_of, versions};
use axum::extract::{Path, State};
use axum::routing::{get, post};
use axum::Router;
use headla_core::files::COLLECTION;
use headla_core::Key;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/files/{id}/revisions", get(list))
        .route("/files/{id}/revisions/{version}", get(read))
        .route("/files/{id}/revisions/{version}/restore", post(restore))
}

#[utoipa::path(get, path = "/files/{id}/revisions", tag = "files", security(("bearer" = []), ()), params(("id" = i64, Path), crate::http::openapi::PageParams),
    responses((status = 200, body = crate::http::openapi::ItemList, description = "The versions of the file's metadata, newest first: who, when, the metadata and what changed (a decimal is a text, as in the file); paged with `limit` and `page` or `offset`")))]
pub async fn list(
    State(s): State<AppState>,
    Auth(acc): Auth,
    ItemQuery(q): ItemQuery,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    versions(&s, (COLLECTION, Key::from(parse_id(&id)?)), &q, &acc).await
}

#[utoipa::path(get, path = "/files/{id}/revisions/{version}", tag = "files", security(("bearer" = []), ()),
    params(("id" = i64, Path), ("version" = i32, Path)), responses((status = 200, body = crate::http::openapi::ItemData, description = "One version of the file's metadata (a decimal is a text, as in the file)")))]
pub async fn read(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path((id, version)): Path<(String, String)>,
) -> ApiResult<Reply> {
    let file = (COLLECTION, Key::from(parse_id(&id)?));
    one_version(&s, file, &version, &acc).await
}

#[utoipa::path(post, path = "/files/{id}/revisions/{version}/restore", tag = "files", security(("bearer" = []), ()),
    params(("id" = i64, Path), ("version" = i32, Path)),
    responses((status = 200, body = crate::http::openapi::ItemData, description = "The file's metadata after the version was put back (a new version); what is known from the bytes stays as it is")))]
pub async fn restore(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path((id, version)): Path<(String, String)>,
) -> ApiResult<Reply> {
    let (id, version) = (parse_id(&id)?, version_of(&version)?);
    Ok(Reply::data(
        s.services.files.restore(id, version, &acc).await?,
    ))
}
