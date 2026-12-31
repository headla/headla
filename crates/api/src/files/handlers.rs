//! `/files` and `/assets`: upload, list, read, change and delete files, and send their bytes.

use super::form::Form;
use super::send::{accept, file_response, names, wants_download};
use crate::http::error::ApiResult;
use crate::http::extract::{parse_id, Auth, ItemQuery, JsonBody, RawQuery};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use axum::extract::multipart::MultipartRejection;
use axum::extract::{Multipart, Path, State};
use axum::http::HeaderMap;
use axum::response::Response;
use axum::Extension;
use headla_core::files::Transform;
use headla_core::{ApiError, Key};
use headla_services::files::Ahead;
use serde_json::Value;

/// The upload form as the OpenAPI document describes it (only a description: `super::form` reads the form).
#[derive(Debug, utoipa::ToSchema)]
pub struct UploadForm {
    #[schema(value_type = String, format = Binary)]
    pub file: Vec<u8>,
    pub title: Option<String>,
    pub description: Option<String>,
}

#[utoipa::path(post, path = "/files", tag = "files", security(("bearer" = []), ()),
    request_body(content = UploadForm, content_type = "multipart/form-data", description = "The file in the field `file`, optionally `title` and `description`"),
    responses((status = 200, body = crate::http::openapi::ItemData, description = "The new file's metadata"), (status = 400, description = "The file is empty or larger than the project accepts"),
        (status = 415, description = "Not multipart/form-data, or a type this project does not accept"),
        (status = 503, description = "Too many files are being uploaded at once: there was no room for this one within a few seconds", headers(("Retry-After" = u64, description = "The seconds to wait before the next try")))))]
pub async fn upload(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Extension(ahead): Extension<Ahead>,
    form: Result<Multipart, MultipartRejection>,
) -> ApiResult<Reply> {
    // Nothing of the form has been read yet: who may not upload is told so first (issue #1488).
    s.services.files.may_upload(&acc).await?;
    let form = form.map_err(|_| {
        ApiError::UnsupportedMediaType("The upload has to be multipart/form-data.".into())
    })?;
    // Room in memory comes before the first byte, too (issue #1489).
    let share = s.services.files.begin(&acc).await?;
    let reader = Form { ahead, share };
    let most = s.services.files.limits().max_bytes;
    let up = reader.read(form, most).await?;
    Ok(Reply::data(s.services.files.upload(up, &acc).await?))
}

#[utoipa::path(get, path = "/files", tag = "files", params(crate::http::openapi::ItemQueryParams, crate::http::openapi::CursorParams), security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::ItemsListed, description = "Files, the counts asked for with `count`, and with `after` the cursor of the next page (`next`)")))]
pub async fn list(
    State(s): State<AppState>,
    Auth(acc): Auth,
    ItemQuery(q): ItemQuery,
) -> ApiResult<Reply> {
    crate::items::handlers::listed(&s, headla_core::files::COLLECTION, &q, &acc).await
}

#[utoipa::path(get, path = "/files/{id}", tag = "files", security(("bearer" = []), ()),
    params(("id" = i64, Path), crate::http::openapi::ItemQueryParams,
        ("rights" = Option<String>, Query, description = "update,delete: say beside the file whether the caller may change and delete it")),
    responses((status = 200, body = crate::http::openapi::schemas::OneItem, description = "One file's metadata, and the rights asked for")))]
pub async fn read(
    State(s): State<AppState>,
    Auth(acc): Auth,
    ItemQuery(q): ItemQuery,
    RawQuery(raw): RawQuery,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    let file = (headla_core::files::COLLECTION, Key::from(parse_id(&id)?));
    crate::items::handlers::one(&s, file, (&q, &raw), &acc).await
}

#[utoipa::path(patch, path = "/files/{id}", tag = "files", request_body = crate::http::openapi::Object, security(("bearer" = []), ()), params(("id" = i64, Path)),
    responses((status = 200, body = crate::http::openapi::ItemData, description = "The changed metadata: the title, the filename, the description and the fields the project added")))]
pub async fn update(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
    JsonBody(body): JsonBody<Value>,
) -> ApiResult<Reply> {
    Ok(Reply::data(
        s.services.files.update(parse_id(&id)?, &body, &acc).await?,
    ))
}

#[utoipa::path(delete, path = "/files/{id}", tag = "files", security(("bearer" = []), ()), params(("id" = i64, Path)), responses((status = 204, description = "Deleted, with its bytes and resized copies")))]
pub async fn delete(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(id): Path<String>,
) -> ApiResult<Reply> {
    s.services.files.delete(parse_id(&id)?, &acc).await?;
    Ok(Reply::NoContent)
}

#[utoipa::path(get, path = "/assets/{id}", tag = "files", security(("bearer" = []), ()),
    params(("id" = i64, Path), ("width" = Option<u32>, Query), ("height" = Option<u32>, Query), ("fit" = Option<String>, Query, description = "cover, contain or inside"),
        ("crop" = Option<String>, Query, description = "left,top,width,height"), ("format" = Option<String>, Query, description = "png, jpeg, webp or auto (WebP for a PNG when the `Accept` header names `image/webp`, else the picture's own format); the picture's own format when not given. WebP is written without loss only, so auto keeps a JPEG as JPEG. A picture that has the format already is sent as it is when no size, crop or quality is asked for"),
        ("quality" = Option<u8>, Query, description = "1 to 100, for a JPEG answer; it changes nothing in a PNG or WebP answer, which is written without loss"), ("download" = Option<bool>, Query)),
    responses(super::answers::AssetBytes,
        (status = 304, description = "The request has these bytes"), (status = 416, description = "The `Range` is outside the file, or asks for more than one part (`UNSERVABLE_RANGE`)",
            headers(("Content-Range" = String, description = "`bytes */` and the size of the file")))))]
pub async fn asset(
    State(s): State<AppState>,
    Auth(acc): Auth,
    RawQuery(pairs): RawQuery,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> ApiResult<Response> {
    let transform = Transform::parse(&pairs)
        .map_err(ApiError::invalid_query)?
        .map(|t| t.accepting(&accept(&headers)));
    let served = s
        .services
        .files
        .serve(
            parse_id(&id)?,
            transform,
            wants_download(&pairs),
            &acc,
            |tag| names(&headers, tag),
        )
        .await?;
    Ok(file_response(served, &headers))
}
