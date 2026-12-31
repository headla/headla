//! `/items/:collection[/:id]`: read, create, update and delete items, one or many.

use super::key_of;
use crate::http::error::ApiResult;
use crate::http::extract::{Auth, ItemQuery, JsonBody, RawQuery};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use axum::{
    extract::{Path, State},
    http::StatusCode,
    routing::get,
    Router,
};
use headla_core::{ApiError, Caller, Key, Query};
use headla_wire::items::Item;
use serde_json::{json, Value};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route(
            "/{collection}",
            get(list)
                .post(create)
                .patch(update_many)
                .delete(delete_many),
        )
        .route("/{collection}/{id}", get(read).patch(update).delete(delete))
}

/// Read items back after a write, or just their ids when the read fails (a database that does not answer, a missing right, more linked
/// items than an answer may show): the write is done, so the answer names every item and is no refusal (issue #1648).
async fn read_back(s: &AppState, coll: &str, ids: Vec<Key>, q: &Query, acc: &Caller) -> Value {
    match s.services.items.read_back(coll, &ids, q, acc).await {
        Ok(items) => Value::Array(items),
        Err(_) => ids.into_iter().map(only_id).collect(),
    }
}

/// An item that is not read back: its id.
fn only_id(id: Key) -> Value {
    serde_json::to_value(Item::with_id(id.to_value())).unwrap_or(Value::Null)
}

/// One item after a write, or just its id when it can't be read.
async fn read_one(s: &AppState, coll: &str, id: Key, q: &Query, acc: &Caller) -> Value {
    s.services
        .items
        .get(coll, id, q, acc)
        .await
        .unwrap_or_else(|_| only_id(id))
}

#[utoipa::path(get, path = "/items/{collection}", tag = "items", security(("bearer" = []), ()),
    params(("collection" = String, Path), crate::http::openapi::ItemQueryParams, crate::http::openapi::CursorParams), responses((status = 200, body = crate::http::openapi::ItemsListed, description = "Items, the counts asked for with `count`, and with `after` the cursor of the next page (`next`)")))]
pub async fn list(
    State(s): State<AppState>,
    Auth(acc): Auth,
    ItemQuery(q): ItemQuery,
    Path(coll): Path<String>,
) -> ApiResult<Reply> {
    listed(&s, &coll, &q, &acc).await
}

/// One page of the items of `coll` with the counts asked for: the list of a collection, and of the files (`/files`).
pub(crate) async fn listed(s: &AppState, coll: &str, q: &Query, acc: &Caller) -> ApiResult<Reply> {
    let listed = s.services.items.list_page(coll, q, acc).await?;
    if q.after.is_none() {
        return Ok(Reply::WithCount(listed.data, listed.count));
    }
    // A list read by cursor (issue #525) also says where its next page starts: `next`, null after the last page.
    let mut body = json!({"data": listed.data, "next": listed.next});
    if listed.count.as_object().is_some_and(|o| !o.is_empty()) {
        body["count"] = listed.count;
    }
    Ok(Reply::Raw(StatusCode::OK, body))
}

#[utoipa::path(get, path = "/items/{collection}/{id}", tag = "items", security(("bearer" = []), ()),
    params(("collection" = String, Path), ("id" = i64, Path), crate::http::openapi::ItemQueryParams,
        ("rights" = Option<String>, Query, description = "update,delete: say beside the item whether the caller may change and delete it")),
    responses((status = 200, body = crate::http::openapi::schemas::OneItem, description = "One item, and the rights asked for")))]
pub async fn read(
    State(s): State<AppState>,
    Auth(acc): Auth,
    ItemQuery(q): ItemQuery,
    RawQuery(raw): RawQuery,
    Path((coll, id)): Path<(String, String)>,
) -> ApiResult<Reply> {
    let key = key_of(&s, &coll, &id, &acc).await?;
    one(&s, (&coll, key), (&q, &raw), &acc).await
}

/// The item `key` of `coll` with the fields asked for, and beside it the rights asked for: the read of an item, and of a file (`/files/{id}`).
pub(crate) async fn one(
    s: &AppState,
    (coll, key): (&str, Key),
    (q, raw): (&Query, &[(String, String)]),
    acc: &Caller,
) -> ApiResult<Reply> {
    let asked = super::rights::asked(raw)?;
    let data = s.services.items.get(coll, key, q, acc).await?;
    if asked.is_empty() {
        return Ok(Reply::data(data));
    }
    let rights = super::rights::of(s, coll, key, &asked, acc).await?;
    Ok(Reply::Raw(
        StatusCode::OK,
        json!({ "data": data, "rights": rights }),
    ))
}

#[utoipa::path(post, path = "/items/{collection}", tag = "items", request_body = crate::http::openapi::ItemsInput, security(("bearer" = []), ()),
    params(("collection" = String, Path), crate::http::openapi::ItemQueryParams), responses((status = 200, body = crate::http::openapi::ItemData, description = "Created item(s). A list of items is saved whole or not at all: when one of them is refused, the request creates nothing. One request makes at most 5,000 changes, the items its relation fields write included. A new item may give its own `id`; in a collection with number keys only an administrator may, a number from 1 to 9007199253740991. Anybody else leaves it out: the answer is 400 with the reason `ADMINISTRATOR_ONLY` on `id`, also for a new item in a relation field")))]
pub async fn create(
    State(s): State<AppState>,
    Auth(acc): Auth,
    ItemQuery(q): ItemQuery,
    Path(coll): Path<String>,
    JsonBody(body): JsonBody<Value>,
) -> ApiResult<Reply> {
    let items = &s.services.items;
    if let Value::Array(list) = &body {
        let ids = items.create_many(&coll, list, &acc).await?;
        return Ok(Reply::data(read_back(&s, &coll, ids, &q, &acc).await));
    }
    let id = items.create(&coll, &body, &acc).await?;
    Ok(Reply::data(read_one(&s, &coll, id, &q, &acc).await))
}

#[utoipa::path(patch, path = "/items/{collection}/{id}", tag = "items", request_body = crate::http::openapi::Object, security(("bearer" = []), ()),
    params(("collection" = String, Path), ("id" = i64, Path), crate::http::openapi::ItemQueryParams), responses((status = 200, body = crate::http::openapi::ItemData, description = "Updated item")))]
pub async fn update(
    State(s): State<AppState>,
    Auth(acc): Auth,
    ItemQuery(q): ItemQuery,
    Path((coll, id)): Path<(String, String)>,
    JsonBody(body): JsonBody<Value>,
) -> ApiResult<Reply> {
    let id = key_of(&s, &coll, &id, &acc).await?;
    s.services.items.update(&coll, id, &body, &acc).await?;
    Ok(Reply::data(read_one(&s, &coll, id, &q, &acc).await))
}

/// A key as the text a request names it: a number or a UUID written as text.
fn key_text(v: &Value) -> Option<String> {
    match v {
        Value::Number(n) => Some(n.to_string()),
        Value::String(s) => Some(s.clone()),
        _ => None,
    }
}

/// `[{"id", …}, …]` or `{"keys": [...], "data": {...}}` as (key text, changes) pairs.
fn batch(body: &Value) -> Result<Vec<(String, &Value)>, ApiError> {
    if let Value::Array(list) = body {
        return list
            .iter()
            .map(|one| {
                let id = one.get("id").and_then(key_text).ok_or_else(|| {
                    ApiError::invalid_payload("Each item in a batch update needs an \"id\".")
                })?;
                Ok((id, one))
            })
            .collect();
    }
    let keys = body.get("keys").and_then(|k| k.as_array()).ok_or_else(|| {
        ApiError::invalid_payload("Send {\"keys\": [...], \"data\": {...}} or an array of items.")
    })?;
    let data = body
        .get("data")
        .ok_or_else(|| ApiError::invalid_payload("\"data\" is required."))?;
    keys.iter()
        .map(|k| {
            key_text(k)
                .map(|id| (id, data))
                .ok_or_else(|| ApiError::invalid_payload("Keys must be whole numbers or UUIDs."))
        })
        .collect()
}

#[utoipa::path(patch, path = "/items/{collection}", tag = "items", request_body = crate::http::openapi::BatchUpdate, security(("bearer" = []), ()),
    params(("collection" = String, Path), crate::http::openapi::ItemQueryParams), responses((status = 200, body = crate::http::openapi::ItemData, description = "Updated item(s). A list of items is saved whole or not at all: when one of them is refused, the request changes nothing. One request makes at most 5,000 changes, the items its relation fields write included")))]
pub async fn update_many(
    State(s): State<AppState>,
    Auth(acc): Auth,
    ItemQuery(q): ItemQuery,
    Path(coll): Path<String>,
    JsonBody(body): JsonBody<Value>,
) -> ApiResult<Reply> {
    let items = &s.services.items;
    if items.known(&coll, &acc).await?.is_single {
        let id = items.upsert_single(&coll, &body, &acc).await?;
        return Ok(Reply::data(read_one(&s, &coll, id, &q, &acc).await));
    }
    let ids = items.update_many(&coll, &batch(&body)?, &acc).await?;
    Ok(Reply::data(read_back(&s, &coll, ids, &q, &acc).await))
}

#[utoipa::path(delete, path = "/items/{collection}/{id}", tag = "items", security(("bearer" = []), ()),
    params(("collection" = String, Path), ("id" = i64, Path)), responses((status = 204, description = "Deleted")))]
pub async fn delete(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path((coll, id)): Path<(String, String)>,
) -> ApiResult<Reply> {
    let key = key_of(&s, &coll, &id, &acc).await?;
    s.services.items.delete(&coll, key, &acc).await?;
    Ok(Reply::NoContent)
}

#[utoipa::path(delete, path = "/items/{collection}", tag = "items", request_body = crate::http::openapi::Keys, security(("bearer" = []), ()),
    params(("collection" = String, Path)), responses((status = 204, description = "Deleted. The items are removed all or not at all: when one of them is refused, the request removes nothing. One request removes at most 5,000 items")))]
pub async fn delete_many(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(coll): Path<String>,
    JsonBody(body): JsonBody<Value>,
) -> ApiResult<Reply> {
    s.services.items.known(&coll, &acc).await?;
    let keys = body
        .as_array()
        .or_else(|| body.get("keys").and_then(|k| k.as_array()))
        .ok_or_else(|| ApiError::invalid_payload("Send an array of ids or {\"keys\": [...]}."))?;
    let not_a_key = || ApiError::invalid_payload("Keys must be whole numbers or UUIDs.");
    let keys: Vec<String> = keys
        .iter()
        .map(|k| key_text(k).ok_or_else(not_a_key))
        .collect::<Result<_, _>>()?;
    s.services.items.delete_many(&coll, &keys, &acc).await?;
    Ok(Reply::NoContent)
}
