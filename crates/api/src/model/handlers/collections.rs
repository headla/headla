//! `/collections`: list, read, create, change and delete collections.

use crate::http::error::ApiResult;
use crate::http::extract::{Auth, JsonBody};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use crate::model::dto::{
    collection_json, collection_order, collection_patch, new_collection, sql_preview, Preview,
};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::Router;
use headla_services::SeenCollection;
use serde_json::Value;

/// The answer that lists collections of the caller's model view.
fn collections_reply(list: &[SeenCollection]) -> Reply {
    Reply::data(list.iter().map(collection_json).collect::<Vec<_>>())
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list).post(create).put(reorder))
        .route("/{collection}", get(read).patch(update).delete(delete))
        .route("/{collection}/rename", post(super::rename::collection))
}

#[utoipa::path(get, path = "/collections", tag = "schema", security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::List<headla_wire::model::Collection>, description = "Readable collections")))]
pub async fn list(State(s): State<AppState>, Auth(acc): Auth) -> ApiResult<Reply> {
    let list = s.services.schema.model_view(&acc).await?;
    Ok(collections_reply(&list))
}

#[utoipa::path(get, path = "/collections/{collection}", tag = "schema", security(("bearer" = []), ()), params(("collection" = String, Path)), responses((status = 200, body = crate::http::openapi::Data<headla_wire::model::Collection>, description = "One collection")))]
pub async fn read(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(coll): Path<String>,
) -> ApiResult<Reply> {
    Ok(Reply::data(collection_json(
        &s.services.schema.model_view_of(&coll, &acc).await?,
    )))
}

#[utoipa::path(post, path = "/collections", tag = "schema", request_body = headla_wire::model_change::NewCollection, params(Preview), security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<crate::http::openapi::answers::CollectionOrSql>, description = "The new collection, or its SQL"), (status = 422, description = "PROPERTY_NOT_APPLICABLE: a relation-only property for a field that is not a relation")))]
pub async fn create(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Query(p): Query<Preview>,
    JsonBody(b): JsonBody<Value>,
) -> ApiResult<Reply> {
    let new = new_collection(&b)?;
    if p.wanted() {
        let sql = s.services.schema.preview_collection(new, &acc).await?;
        return Ok(Reply::data(sql_preview(sql)));
    }
    let name = new.name.clone();
    let schema = &s.services.schema;
    schema.create_collection(new, &acc).await?;
    Ok(Reply::data(collection_json(
        &schema
            .model_view_written(&name, "insert", &[], &acc)
            .await?,
    )))
}

#[utoipa::path(patch, path = "/collections/{collection}", tag = "schema", request_body = headla_wire::model_change::CollectionChange, security(("bearer" = []), ()), params(("collection" = String, Path)), responses((status = 200, body = crate::http::openapi::Data<headla_wire::model::Collection>, description = "The changed collection")))]
pub async fn update(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(coll): Path<String>,
    JsonBody(b): JsonBody<Value>,
) -> ApiResult<Reply> {
    s.services
        .schema
        .update_collection(&coll, &collection_patch(&b)?, &acc)
        .await?;
    Ok(Reply::data(collection_json(
        &s.services
            .schema
            .model_view_written(&coll, "update", &[], &acc)
            .await?,
    )))
}

#[utoipa::path(put, path = "/collections", tag = "schema", request_body = headla_wire::model_order::CollectionOrder, security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::List<headla_wire::model::Collection>, description = "The collections the caller may read, in the new order")))]
pub async fn reorder(
    State(s): State<AppState>,
    Auth(acc): Auth,
    JsonBody(b): JsonBody<Value>,
) -> ApiResult<Reply> {
    let order = collection_order(&b)?;
    s.services.schema.order_collections(&order, &acc).await?;
    let list = s.services.schema.model_view(&acc).await?;
    Ok(collections_reply(&list))
}

#[utoipa::path(delete, path = "/collections/{collection}", tag = "schema", security(("bearer" = []), ()), params(("collection" = String, Path)), responses((status = 204, description = "Deleted")))]
pub async fn delete(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(coll): Path<String>,
) -> ApiResult<Reply> {
    s.services.schema.delete_collection(&coll, &acc).await?;
    Ok(Reply::NoContent)
}
