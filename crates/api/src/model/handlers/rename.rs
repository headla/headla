//! `POST /collections/{collection}/rename` and `POST /fields/{collection}/{field}/rename`: change the key (the table or the column)
//! and everything that names it in one transaction; with `?preview=true` only say what the change would touch.

use crate::http::error::ApiResult;
use crate::http::extract::{Auth, JsonBody, Lang};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use crate::model::dto::{collection_wire, field_wire_in, Preview};
use crate::model::rename_dto::{rename_json, rename_request};
use axum::extract::{Path, Query, State};
use headla_core::model::rename::Change;
use headla_services::RenameRequest;
use headla_wire::model::RenamedItem;
use serde_json::Value;
use std::future::Future;

/// Preview or make the change and answer with what it touches; once it is made, the answer also holds what `made` reads back
/// (left unread for a preview).
async fn renamed(
    s: &AppState,
    (change, days): (Change, u32),
    preview: bool,
    acc: &headla_core::Caller,
    made: impl Future<Output = ApiResult<Option<RenamedItem>>>,
) -> ApiResult<Reply> {
    let schema = &s.services.schema;
    if preview {
        let impact = schema.rename_impact(change, acc).await?;
        return Ok(Reply::data(rename_json(&impact, None)));
    }
    let impact = schema
        .rename(change, RenameRequest { alias_days: days }, acc)
        .await?;
    Ok(Reply::data(rename_json(&impact, made.await?)))
}

#[utoipa::path(post, path = "/collections/{collection}/rename", tag = "schema", request_body = headla_wire::model_change::RenameBody, security(("bearer" = []), ()), params(("collection" = String, Path), Preview), responses((status = 200, body = crate::http::openapi::Data<headla_wire::model::Renamed>, description = "What the rename touches, and the renamed collection"), (status = 409, description = "The new key is taken")))]
pub async fn collection(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(old): Path<String>,
    Query(p): Query<Preview>,
    JsonBody(b): JsonBody<Value>,
) -> ApiResult<Reply> {
    let (new, days) = rename_request(&b)?;
    let change = Change::Collection {
        old,
        new: new.clone(),
    };
    let made = async {
        let c = s
            .services
            .schema
            .model_view_written(&new, "update", &[], &acc);
        Ok(Some(RenamedItem::Collection(Box::new(collection_wire(
            &c.await?,
        )))))
    };
    renamed(&s, (change, days), p.wanted(), &acc, made).await
}

#[utoipa::path(post, path = "/fields/{collection}/{field}/rename", tag = "schema", request_body = headla_wire::model_change::RenameBody, security(("bearer" = []), ()), params(("collection" = String, Path), ("field" = String, Path), Preview), responses((status = 200, body = crate::http::openapi::Data<headla_wire::model::Renamed>, description = "What the rename touches, and the renamed field"), (status = 409, description = "The new key is taken")))]
pub async fn field(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path((collection, old)): Path<(String, String)>,
    Query(p): Query<Preview>,
    Lang(lang): Lang,
    JsonBody(b): JsonBody<Value>,
) -> ApiResult<Reply> {
    let (new, days) = rename_request(&b)?;
    let change = Change::Field {
        collection: collection.clone(),
        old,
        new: new.clone(),
    };
    let made = async {
        let c = s
            .services
            .schema
            .model_view_written(&collection, "update", &[], &acc);
        let c = c.await?;
        // The caller chose the new key, but a field it may not see stays out of the answer (review of #743).
        Ok(c.seen_field(&new)
            .map(|f| RenamedItem::Field(Box::new(field_wire_in(&collection, f, lang)))))
    };
    renamed(&s, (change, days), p.wanted(), &acc, made).await
}
