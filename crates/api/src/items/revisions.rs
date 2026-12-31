//! The versions of an item over HTTP (issue #26), under `/items/{collection}/{id}`: its revisions (list, one, restore), its draft (read, save, throw
//! away, publish) and the changes scheduled for it (list, set, cancel). Who may do what is decided by the services: reading the history, the draft
//! and the schedules needs the right to read the collection and to change the item, and the columns shown are the ones the caller may read.
//! The draft and the schedules of a file are the same handlers under `/files/{id}` (issue #1470; `file_paths` describes them in the OpenAPI
//! document); its revisions are in `files/revisions.rs`.

use super::key_of;
use crate::http::error::ApiResult;
use crate::http::extract::{Auth, ItemQuery, JsonBody};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use axum::extract::{Path, State};
use axum::routing::{delete, get, post};
use axum::Router;
use headla_core::items::revisions::{NewSchedule, SavedDraft};
use headla_core::{ApiError, Caller, Key, Query};
use headla_wire::versions::Publish;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// The item a path names. Below `/files/{id}` no collection stands in the path: the item is a file.
#[derive(Debug, Deserialize)]
pub struct Named {
    #[serde(default = "files")]
    collection: String,
    id: String,
}

fn files() -> String {
    headla_core::files::COLLECTION.into()
}

impl Named {
    /// The key of the item; refused before it is read when the caller holds no right to the collection.
    async fn key(&self, s: &AppState, caller: &Caller) -> ApiResult<Key> {
        Ok(key_of(s, &self.collection, &self.id, caller).await?)
    }
}

/// The scheduled change a path names.
#[derive(Debug, Deserialize)]
pub struct Scheduled {
    schedule: String,
}

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/{collection}/{id}/revisions", get(list))
        .route("/{collection}/{id}/revisions/{version}", get(read))
        .route(
            "/{collection}/{id}/revisions/{version}/restore",
            post(restore),
        )
        .merge(waiting("/{collection}/{id}"))
}

/// The routes of what waits for the item at the path `item` (`/{collection}/{id}`, `/files/{id}`): its draft and its scheduled changes.
pub fn waiting(item: &str) -> Router<AppState> {
    let at = |rest: &str| format!("{item}/{rest}");
    Router::new()
        .route(
            &at("draft"),
            get(draft).patch(save_draft).delete(discard_draft),
        )
        .route(&at("publish"), post(publish))
        .route(&at("schedules"), get(schedules).post(schedule))
        .route(&at("schedules/{schedule}"), delete(cancel))
}

/// A version number in a path; one that is not a whole number is a version that is not there.
pub(crate) fn version_of(text: &str) -> Result<i32, ApiError> {
    text.parse::<i32>()
        .map_err(|_| ApiError::not_found("Version not found."))
}

fn shown<T: Serialize>(v: &T) -> Result<Reply, ApiError> {
    serde_json::to_value(v)
        .map(Reply::data)
        .map_err(|e| ApiError::internal(e.to_string()))
}

/// The item as the caller may read it after a change.
async fn item_now(s: &AppState, coll: &str, id: Key, acc: &Caller) -> ApiResult<Reply> {
    Ok(Reply::data(
        s.services
            .items
            .get(coll, id, &Query::default(), acc)
            .await?,
    ))
}

/// The page of versions `q` asks for of an item, or of a file (`/files/{id}/revisions`).
pub(crate) async fn versions(
    s: &AppState,
    (coll, key): (&str, Key),
    q: &Query,
    acc: &Caller,
) -> ApiResult<Reply> {
    let page = (q.limit, q.effective_offset()?);
    Ok(shown(
        &s.services.revisions.list(coll, key, page, acc).await?,
    )?)
}

/// One version of an item, or of a file, by the number in the path.
pub(crate) async fn one_version(
    s: &AppState,
    (coll, key): (&str, Key),
    version: &str,
    acc: &Caller,
) -> ApiResult<Reply> {
    let version = version_of(version)?;
    let found = s.services.revisions.get(coll, key, version, acc).await?;
    Ok(shown(&found)?)
}

#[utoipa::path(get, path = "/items/{collection}/{id}/revisions", tag = "items", security(("bearer" = []), ()), params(("collection" = String, Path), ("id" = i64, Path), crate::http::openapi::PageParams),
    responses((status = 200, body = crate::http::openapi::ItemList, description = "The versions of the item, newest first: who, when, the row and what changed (a decimal is a text, as in the item); paged with `limit` and `page` or `offset`")))]
pub async fn list(
    State(s): State<AppState>,
    Auth(acc): Auth,
    ItemQuery(q): ItemQuery,
    Path((coll, id)): Path<(String, String)>,
) -> ApiResult<Reply> {
    let key = key_of(&s, &coll, &id, &acc).await?;
    versions(&s, (&coll, key), &q, &acc).await
}

#[utoipa::path(get, path = "/items/{collection}/{id}/revisions/{version}", tag = "items", security(("bearer" = []), ()),
    params(("collection" = String, Path), ("id" = i64, Path), ("version" = i32, Path)), responses((status = 200, body = crate::http::openapi::ItemData, description = "One version of the item (a decimal is a text, as in the item)")))]
pub async fn read(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path((coll, id, version)): Path<(String, String, String)>,
) -> ApiResult<Reply> {
    let key = key_of(&s, &coll, &id, &acc).await?;
    one_version(&s, (&coll, key), &version, &acc).await
}

#[utoipa::path(post, path = "/items/{collection}/{id}/revisions/{version}/restore", tag = "items", security(("bearer" = []), ()),
    params(("collection" = String, Path), ("id" = i64, Path), ("version" = i32, Path)),
    responses((status = 200, body = crate::http::openapi::ItemData, description = "The item after the version was put back (a new version)")))]
pub async fn restore(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path((coll, id, version)): Path<(String, String, String)>,
) -> ApiResult<Reply> {
    let id = key_of(&s, &coll, &id, &acc).await?;
    s.services
        .revisions
        .restore(&coll, id, version_of(&version)?, &acc)
        .await?;
    item_now(&s, &coll, id, &acc).await
}

#[utoipa::path(get, path = "/items/{collection}/{id}/draft", tag = "items", security(("bearer" = []), ()), params(("collection" = String, Path), ("id" = i64, Path)),
    responses((status = 200, body = crate::http::openapi::ItemData, description = "The draft of the item (its version, its fields, who saved it, when), or null when it has none. `hidden` is true when your publish of it would also change fields that you may not read, and is left out otherwise")))]
pub async fn draft(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(item): Path<Named>,
) -> ApiResult<Reply> {
    Ok(shown(
        &s.services
            .revisions
            .draft(&item.collection, item.key(&s, &acc).await?, &acc)
            .await?,
    )?)
}

#[utoipa::path(patch, path = "/items/{collection}/{id}/draft", tag = "items", request_body = crate::http::openapi::Object, security(("bearer" = []), ()), params(("collection" = String, Path), ("id" = i64, Path)),
    responses((status = 200, body = crate::http::openapi::ItemData, description = "The draft after the fields were added to it; the item itself is not changed. `presets` names the fields that your presets filled in at this save, `previous_version` is the version of the draft that the fields were added to (null when there was none), and `hidden` is true when your publish of it would also change fields that you may not read")))]
pub async fn save_draft(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(item): Path<Named>,
    JsonBody(body): JsonBody<Value>,
) -> ApiResult<Reply> {
    let key = item.key(&s, &acc).await?;
    let revisions = &s.services.revisions;
    let draft = revisions
        .save_draft(&item.collection, key, &body, &acc)
        .await?;
    Ok(shown(&SavedDraft {
        presets: draft.presets.clone(),
        previous_version: draft.previous_version,
        draft,
    })?)
}

#[utoipa::path(delete, path = "/items/{collection}/{id}/draft", tag = "items", security(("bearer" = []), ()), params(("collection" = String, Path), ("id" = i64, Path)),
    responses((status = 204, description = "The draft is thrown away")))]
pub async fn discard_draft(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(item): Path<Named>,
) -> ApiResult<Reply> {
    s.services
        .revisions
        .discard_draft(&item.collection, item.key(&s, &acc).await?, &acc)
        .await?;
    Ok(Reply::NoContent)
}

#[utoipa::path(post, path = "/items/{collection}/{id}/publish", tag = "items", request_body = headla_wire::versions::Publish, security(("bearer" = []), ()), params(("collection" = String, Path), ("id" = i64, Path)),
    responses((status = 200, body = crate::http::openapi::ItemData, description = "The item after its draft was made live (a new version)"),
        (status = 409, description = "The draft was changed since the version in the body; nothing is written")))]
pub async fn publish(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(item): Path<Named>,
    JsonBody(Publish { version }): JsonBody<Publish>,
) -> ApiResult<Reply> {
    let id = item.key(&s, &acc).await?;
    s.services
        .revisions
        .publish_draft(&item.collection, id, version, &acc)
        .await?;
    item_now(&s, &item.collection, id, &acc).await
}

#[utoipa::path(get, path = "/items/{collection}/{id}/schedules", tag = "items", security(("bearer" = []), ()), params(("collection" = String, Path), ("id" = i64, Path)),
    responses((status = 200, body = crate::http::openapi::ItemList, description = "The changes set for the item: those still to happen first")))]
pub async fn schedules(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(item): Path<Named>,
) -> ApiResult<Reply> {
    Ok(shown(
        &s.services
            .revisions
            .schedules(&item.collection, item.key(&s, &acc).await?, &acc)
            .await?,
    )?)
}

#[utoipa::path(post, path = "/items/{collection}/{id}/schedules", tag = "items", request_body = headla_wire::versions::NewSchedule, security(("bearer" = []), ()), params(("collection" = String, Path), ("id" = i64, Path)),
    responses((status = 200, body = crate::http::openapi::ItemData, description = "The change that was set: `publish` makes the draft live at `run_at` when it still has the version `draft_version`, `change` sets the fields of `changes`"),
        (status = 409, description = "The item has no draft to publish, or it was changed since the version `draft_version`; nothing is set")))]
pub async fn schedule(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(item): Path<Named>,
    JsonBody(body): JsonBody<NewSchedule>,
) -> ApiResult<Reply> {
    let key = item.key(&s, &acc).await?;
    Ok(shown(
        &s.services
            .revisions
            .schedule(&item.collection, key, &body, &acc)
            .await?,
    )?)
}

#[utoipa::path(delete, path = "/items/{collection}/{id}/schedules/{schedule}", tag = "items", security(("bearer" = []), ()),
    params(("collection" = String, Path), ("id" = i64, Path), ("schedule" = i64, Path)), responses((status = 204, description = "The change is cancelled")))]
pub async fn cancel(
    State(s): State<AppState>,
    Auth(acc): Auth,
    Path(item): Path<Named>,
    Path(Scheduled { schedule }): Path<Scheduled>,
) -> ApiResult<Reply> {
    let schedule = schedule
        .parse::<i64>()
        .map_err(|_| ApiError::not_found("Schedule not found."))?;
    s.services
        .revisions
        .cancel_schedule(&item.collection, item.key(&s, &acc).await?, schedule, &acc)
        .await?;
    Ok(Reply::NoContent)
}
