//! `/fields`: list, read, create, change and delete fields.

use crate::http::error::ApiResult;
use crate::http::extract::{Auth, JsonBody, Lang};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use crate::model::dto::{
    field_from_json, field_json, field_order, field_patch, sql_preview, Preview,
};
use axum::extract::{Path, Query, State};
use axum::routing::{get, post};
use axum::Router;
use headla_core::ApiError;
use headla_services::SeenCollection;
use serde_json::Value;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(list))
        .route(
            "/{collection}",
            get(of_collection).post(create).put(reorder),
        )
        .route(
            "/{collection}/{field}",
            get(read).patch(update).delete(delete),
        )
        .route("/{collection}/{field}/rename", post(super::rename::field))
}

/// One field of a collection as the caller sees it; a field it may not see answers 403, like one that does not exist.
fn one(c: &SeenCollection, field: &str, lang: &str) -> Result<Value, ApiError> {
    let f = c.seen_field(field).ok_or_else(ApiError::forbidden)?;
    Ok(field_json(&c.collection, f, lang))
}

/// Every field of a collection as the caller sees it, in the reader's language `lang`.
fn all(c: &SeenCollection, lang: &str) -> Vec<Value> {
    c.fields()
        .map(|f| field_json(&c.collection, f, lang))
        .collect()
}

#[utoipa::path(get, path = "/fields", tag = "schema", security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::List<headla_wire::model::Field>, description = "Fields of readable collections")))]
pub async fn list(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Lang(lang): Lang,
) -> ApiResult<Reply> {
    let model = s.services.schema.model_view(&acc).await?;
    let fields = model.iter().flat_map(|c| all(c, lang));
    Ok(Reply::data(fields.collect::<Vec<_>>()))
}

#[utoipa::path(get, path = "/fields/{collection}", tag = "schema", security(("bearer" = []), ()), params(("collection" = String, Path)), responses((status = 200, body = crate::http::openapi::List<headla_wire::model::Field>, description = "Fields of one collection")))]
pub async fn of_collection(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(coll): Path<String>,
    Lang(lang): Lang,
) -> ApiResult<Reply> {
    let c = s.services.schema.model_view_of(&coll, &acc).await?;
    Ok(Reply::data(all(&c, lang)))
}

#[utoipa::path(get, path = "/fields/{collection}/{field}", tag = "schema", security(("bearer" = []), ()), params(("collection" = String, Path), ("field" = String, Path)), responses((status = 200, body = crate::http::openapi::Data<headla_wire::model::Field>, description = "One field")))]
pub async fn read(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path((coll, field)): Path<(String, String)>,
    Lang(lang): Lang,
) -> ApiResult<Reply> {
    let c = s.services.schema.model_view_of(&coll, &acc).await?;
    Ok(Reply::data(one(&c, &field, lang)?))
}

#[utoipa::path(post, path = "/fields/{collection}", tag = "schema", request_body = headla_wire::model_field::FieldBody, security(("bearer" = []), ()), params(("collection" = String, Path), Preview), responses((status = 200, body = crate::http::openapi::Data<crate::http::openapi::answers::FieldOrSql>, description = "The new field, or its SQL"), (status = 422, description = "PROPERTY_NOT_APPLICABLE: a relation-only property for a field that is not a relation")))]
pub async fn create(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(coll): Path<String>,
    Query(p): Query<Preview>,
    Lang(lang): Lang,
    JsonBody(b): JsonBody<Value>,
) -> ApiResult<Reply> {
    let f = field_from_json(&b)?;
    if p.wanted() {
        let sql = s.services.schema.preview_field(&coll, f, &acc).await?;
        return Ok(Reply::data(sql_preview(sql)));
    }
    let name = f.field.clone();
    let schema = &s.services.schema;
    schema.create_field(&coll, f, &acc).await?;
    let c = schema
        .model_view_written(&coll, "insert", &[&name], &acc)
        .await?;
    Ok(Reply::data(one(&c, &name, lang)?))
}

#[utoipa::path(put, path = "/fields/{collection}", tag = "schema", request_body = headla_wire::model_change::FieldOrder, security(("bearer" = []), ()), params(("collection" = String, Path)), responses((status = 200, body = crate::http::openapi::List<headla_wire::model::Field>, description = "The fields in their new order")))]
pub async fn reorder(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(coll): Path<String>,
    Lang(lang): Lang,
    JsonBody(b): JsonBody<Value>,
) -> ApiResult<Reply> {
    let order = field_order(&b)?;
    let schema = &s.services.schema;
    schema.reorder_fields(&coll, &order, &acc).await?;
    // The order names every field, hidden ones too; the answer still shows only the fields the caller sees (review of #743).
    let c = schema
        .model_view_written(&coll, "update", &[], &acc)
        .await?;
    Ok(Reply::data(all(&c, lang)))
}

#[utoipa::path(patch, path = "/fields/{collection}/{field}", tag = "schema", request_body = headla_wire::model_field::FieldChange, security(("bearer" = []), ()), params(("collection" = String, Path), ("field" = String, Path)), responses((status = 200, body = crate::http::openapi::Data<headla_wire::model::Field>, description = "The changed field"), (status = 204, description = "Changed; the caller may not see the field"), (status = 422, description = "PROPERTY_NOT_APPLICABLE: a relation-only property for a field that is not a relation")))]
pub async fn update(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path((coll, field)): Path<(String, String)>,
    Lang(lang): Lang,
    JsonBody(b): JsonBody<Value>,
) -> ApiResult<Reply> {
    s.services
        .schema
        .update_field(&coll, &field, &field_patch(&b)?, &acc)
        .await?;
    let c = s
        .services
        .schema
        .model_view_written(&coll, "update", &[], &acc)
        .await?;
    // Naming a field in the path does not show it: a field the caller may not see answers with no body (review of #743).
    Ok(c.seen_field(&field).map_or(Reply::NoContent, |f| {
        Reply::data(field_json(&c.collection, f, lang))
    }))
}

#[utoipa::path(delete, path = "/fields/{collection}/{field}", tag = "schema", security(("bearer" = []), ()), params(("collection" = String, Path), ("field" = String, Path)), responses((status = 204, description = "Deleted")))]
pub async fn delete(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path((coll, field)): Path<(String, String)>,
) -> ApiResult<Reply> {
    s.services.schema.delete_field(&coll, &field, &acc).await?;
    Ok(Reply::NoContent)
}
