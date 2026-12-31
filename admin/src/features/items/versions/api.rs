//! `/items/{collection}/{id}/revisions`, `/draft`, `/publish` and `/schedules`: the versions of an item.

use crate::api::parts::in_parts;
use crate::api::typed::{ask, bare, read, send};
use crate::app::state::AppState;
use headla_core::Key;
use headla_wire::items::Item;
use headla_wire::versions::{Draft, NewSchedule, Publish, Revision, SavedDraft, Schedule};
use serde_json::Value;

fn of(coll: &str, id: Key, rest: &str) -> String {
    format!("/items/{coll}/{id}/{rest}")
}

/// The newest versions of an item, newest first. Versions that are too much for one answer are read in parts.
pub async fn revisions(
    st: AppState,
    coll: &str,
    id: Key,
    limit: usize,
) -> Result<Vec<Revision>, String> {
    let path = of(coll, id, "revisions");
    in_parts(st, &path, limit, 0, |version: &Revision| version.id).await
}

/// One version of an item.
pub async fn revision(st: AppState, coll: &str, id: Key, version: i64) -> Result<Revision, String> {
    read(st, &of(coll, id, &format!("revisions/{version}"))).await
}

/// Put a version back: the item as it is after.
pub async fn restore(st: AppState, coll: &str, id: Key, version: i64) -> Result<Item, String> {
    ask(
        st,
        "POST",
        &of(coll, id, &format!("revisions/{version}/restore")),
    )
    .await
}

/// The draft of an item; None when it has none.
pub async fn draft(st: AppState, coll: &str, id: Key) -> Result<Option<Draft>, String> {
    read(st, &of(coll, id, "draft")).await
}

/// Add fields to the draft of an item (the item itself is not changed).
pub async fn save_draft(
    st: AppState,
    coll: &str,
    id: Key,
    fields: &Value,
) -> Result<SavedDraft, String> {
    send(st, "PATCH", &of(coll, id, "draft"), fields).await
}

/// Throw the draft away.
pub async fn discard_draft(st: AppState, coll: &str, id: Key) -> Result<(), String> {
    bare(st, "DELETE", &of(coll, id, "draft")).await
}

/// Make the draft live in the version `seen`; refused when it was changed since.
pub async fn publish(st: AppState, coll: &str, id: Key, seen: i64) -> Result<Item, String> {
    let body = Publish { version: seen };
    send(st, "POST", &of(coll, id, "publish"), &body).await
}

/// The changes set for an item, those still to happen first.
pub async fn schedules(st: AppState, coll: &str, id: Key) -> Result<Vec<Schedule>, String> {
    read(st, &of(coll, id, "schedules")).await
}

/// Set a change for a time.
pub async fn schedule(
    st: AppState,
    coll: &str,
    id: Key,
    new: &NewSchedule,
) -> Result<Schedule, String> {
    send(st, "POST", &of(coll, id, "schedules"), new).await
}

/// Cancel a change that has not run.
pub async fn cancel(st: AppState, coll: &str, id: Key, schedule: i64) -> Result<(), String> {
    bare(
        st,
        "DELETE",
        &of(coll, id, &format!("schedules/{schedule}")),
    )
    .await
}
