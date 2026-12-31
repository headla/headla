//! `/indexes`: an index on several fields of a collection (issue #222). An index on one field is the `index` option of the field.
//! They need the privileges on `headla:schema` that changing a field needs, and `?preview=true` gives the SQL without running it.

use crate::http::error::ApiResult;
use crate::http::extract::{Auth, JsonBody};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use crate::model::dto::{index_fields, index_wire, sql_preview, Preview};
use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::Router;
use serde_json::Value;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/{collection}", get(list).post(create))
        .route("/{collection}/{name}", axum::routing::delete(remove))
}

#[utoipa::path(get, path = "/indexes/{collection}", tag = "schema", security(("bearer" = []), ()), params(("collection" = String, Path)), responses((status = 200, body = crate::http::openapi::List<headla_wire::model::Index>, description = "The indexes on several fields of the collection (needs a select grant on headla:schema)")))]
pub async fn list(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(coll): Path<String>,
) -> ApiResult<Reply> {
    let all = s.services.schema.indexes(&coll, &acc).await?;
    let shown: Vec<_> = all.iter().map(index_wire).collect();
    Ok(Reply::data(
        serde_json::to_value(shown).unwrap_or(Value::Null),
    ))
}

#[utoipa::path(post, path = "/indexes/{collection}", tag = "schema", request_body = headla_wire::model_change::NewIndex, security(("bearer" = []), ()), params(("collection" = String, Path), Preview), responses((status = 200, body = crate::http::openapi::Data<crate::http::openapi::answers::IndexOrSql>, description = "The new index, or its SQL"), (status = 400, description = "Fewer than two fields, a field that cannot be indexed, or a field that is not there"), (status = 409, description = "The same fields are indexed in the same order already")))]
pub async fn create(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(coll): Path<String>,
    Query(p): Query<Preview>,
    JsonBody(b): JsonBody<Value>,
) -> ApiResult<Reply> {
    let fields = index_fields(&b)?;
    if p.wanted() {
        let sql = s.services.schema.preview_index(&coll, fields, &acc).await?;
        return Ok(Reply::data(sql_preview(sql)));
    }
    let made = s.services.schema.create_index(&coll, fields, &acc).await?;
    Ok(Reply::data(
        serde_json::to_value(index_wire(&made)).unwrap_or(Value::Null),
    ))
}

#[utoipa::path(delete, path = "/indexes/{collection}/{name}", tag = "schema", security(("bearer" = []), ()), params(("collection" = String, Path), ("name" = String, Path)), responses((status = 204, description = "Dropped"), (status = 400, description = "The index on the two links of a junction that still has its link_order")))]
pub async fn remove(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path((coll, name)): Path<(String, String)>,
) -> ApiResult<Reply> {
    s.services.schema.delete_index(&coll, &name, &acc).await?;
    Ok(Reply::NoContent)
}
