//! Model routes: `/collections`, `/fields`, `/indexes`, `/relations`, `/model/export` and `/model/import`.

pub mod collections;
pub mod fields;
pub mod indexes;
pub mod rename;

use crate::http::error::ApiResult;
use crate::http::extract::Auth;
use crate::http::extract::JsonBody;
use crate::http::reply::Reply;
use crate::http::state::AppState;
use crate::model::dto::{
    collection_wire, conversion_request, field_wire, relation_json, relation_request, sql_preview,
    Preview,
};
use axum::extract::{Query, State};
use axum::routing::{get, post};
use axum::Router;
use headla_wire::model::MadeRelation;
use headla_wire::model_import::{ExportedIndex, ModelExport};
use serde_json::Value;

pub fn relations() -> Router<AppState> {
    Router::new()
        .route("/", get(list_relations).post(create_relation))
        .route("/convert", post(convert_relation))
}

pub fn export() -> Router<AppState> {
    Router::new()
        .route("/export", get(model_export))
        .route("/import", post(model_import))
}

#[utoipa::path(get, path = "/relations", tag = "schema", security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::List<headla_wire::model::Relation>, description = "Many-to-one relations")))]
pub async fn list_relations(State(s): State<AppState>, Auth(acc): Auth) -> ApiResult<Reply> {
    let list: Vec<Value> = s
        .services
        .schema
        .model_view(&acc)
        .await?
        .iter()
        .flat_map(relation_json)
        .collect();
    Ok(Reply::data(list))
}

#[utoipa::path(post, path = "/relations", tag = "schema", request_body = headla_wire::model_change::NewRelation, params(Preview), security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<crate::http::openapi::answers::RelationOrSql>, description = "The collections the relation changed, or its SQL")))]
pub async fn create_relation(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Query(p): Query<Preview>,
    JsonBody(b): JsonBody<Value>,
) -> ApiResult<Reply> {
    let (kind, req) = relation_request(&b)?;
    if p.wanted() {
        let sql = s
            .services
            .schema
            .preview_relation(&kind, &req, &acc)
            .await?;
        return Ok(Reply::data(sql_preview(sql)));
    }
    let collections = s.services.schema.create_relation(&kind, &req, &acc).await?;
    Ok(Reply::shape(&MadeRelation { kind, collections }))
}

#[utoipa::path(post, path = "/relations/convert", tag = "schema", request_body = headla_wire::model_change::Conversion, params(Preview), security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<crate::http::openapi::answers::RelationOrSql>, description = "The collections the conversion changed, or its SQL"), (status = 409, description = "Items share a target, so the many-to-one can not become a one-to-one")))]
pub async fn convert_relation(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Query(p): Query<Preview>,
    JsonBody(b): JsonBody<Value>,
) -> ApiResult<Reply> {
    let (coll, field, alias) = conversion_request(&b)?;
    let schema = &s.services.schema;
    let target = (coll.as_str(), field.as_str());
    if p.wanted() {
        let sql = schema
            .preview_one_to_one(target, alias.as_deref(), &acc)
            .await?;
        return Ok(Reply::data(sql_preview(sql)));
    }
    let collections = schema
        .convert_to_one_to_one(target, alias.as_deref(), &acc)
        .await?;
    Ok(Reply::shape(&MadeRelation {
        kind: "o2o".into(),
        collections,
    }))
}

#[utoipa::path(get, path = "/model/export", tag = "schema", security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<headla_wire::model_import::ModelExport>, description = "Every collection and field")))]
pub async fn model_export(State(s): State<AppState>, Auth(acc): Auth) -> ApiResult<Reply> {
    let all = s.services.schema.model_view_all(&acc).await?;
    let fields: Vec<_> = all
        .iter()
        .flat_map(|c| c.fields().map(|f| field_wire(&c.collection, f)))
        .collect();
    let indexes: Vec<_> = all
        .iter()
        .flat_map(|c| {
            c.indexes.iter().map(|i| ExportedIndex {
                collection: c.collection.clone(),
                name: i.name.clone(),
                fields: i.fields.clone(),
            })
        })
        .collect();
    // A role is named by its UUID, so the export keeps the same ids after a rename of a key (issue #282). A grant may belong to an
    // access policy (#1182), so the export names the policies too (#1301).
    let access = s.services.roles.exported_access(&acc).await?;
    let export = ModelExport {
        version: 1,
        collections: all.iter().map(collection_wire).collect(),
        fields,
        indexes,
        roles: access
            .roles
            .iter()
            .map(crate::access::dto::role_wire)
            .collect(),
        access_policies: access
            .policies
            .iter()
            .map(crate::access::dto::access_policy_wire)
            .collect(),
        grants: access
            .grants
            .iter()
            .map(crate::access::dto::grant_wire)
            .collect(),
    };
    Ok(Reply::shape(&export))
}

#[utoipa::path(post, path = "/model/import", tag = "schema", request_body = crate::model::import_dto::ModelImportBody, params(Preview), security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::Data<crate::http::openapi::answers::ImportedOrSql>, description = "What the import made and left, or its SQL")))]
pub async fn model_import(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Query(p): Query<Preview>,
    JsonBody(b): JsonBody<Value>,
) -> ApiResult<Reply> {
    use crate::model::import_dto::{export_collections, imported_wire, preview_wire};
    let schema = &s.services.schema;
    // The right first: a caller who may not import learns nothing of what is wrong with a body.
    schema.may_import(&acc).await?;
    let export = export_collections(&b)?;
    let answer = if p.wanted() {
        serde_json::to_value(preview_wire(schema.preview_import(&export, &acc).await?))
    } else {
        serde_json::to_value(imported_wire(schema.import_model(&export, &acc).await?))
    };
    let answer = answer.map_err(|e| {
        headla_core::ApiError::internal(format!(
            "The answer of the import could not be written: {e}"
        ))
    })?;
    Ok(Reply::data(answer))
}
