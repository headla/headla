//! What the tests of revisions share: the item they change, who changes it, two small readers of it, and changes that are set for a time.

#![allow(dead_code)]

use headla_core::items::revisions::{Draft, NewSchedule};
use headla_core::Caller;
use headla_core::Key;
use headla_testkit::{Env, ADMIN_PW, EDITOR_PW};
use serde_json::{json, Value};

/// The demo article the tests change (its key, a number: `articles` is a number collection).
pub const ITEM: Key = Key::Number(2);

pub async fn title_of(env: &Env, admin: &Caller) -> String {
    let q = headla_core::Query {
        fields: vec!["title".into()],
        ..Default::default()
    };
    let item = env
        .services
        .items
        .get("articles", ITEM, &q, admin)
        .await
        .unwrap();
    item["title"].as_str().unwrap_or_default().to_string()
}

/// The value of the field `name` of the article `item`, as `who` reads it.
pub async fn field(env: &Env, item: Key, name: &str, who: &Caller) -> Value {
    let q = headla_core::Query {
        fields: vec![name.into()],
        ..Default::default()
    };
    let found = env.services.items.get("articles", item, &q, who).await;
    found.unwrap()[name].clone()
}

pub async fn rename(env: &Env, admin: &Caller, title: &str) {
    env.services
        .items
        .update("articles", ITEM, &json!({"title": title}), admin)
        .await
        .unwrap();
}

pub async fn admin_and_editor(env: &Env) -> (Caller, Caller) {
    (
        env.caller("admin@example.com", ADMIN_PW).await.unwrap(),
        env.caller("editor@example.com", EDITOR_PW).await.unwrap(),
    )
}

/// The time of every change that waits has come.
pub async fn make_due(env: &Env) {
    sqlx::query(
        "UPDATE headla_schedules SET run_at = now() - interval '1 minute' WHERE state = 'pending'",
    )
    .execute(&env.db.pool)
    .await
    .unwrap();
}

/// A change that is set for a day in 2030.
pub fn at(action: &str, changes: Option<Value>) -> NewSchedule {
    NewSchedule {
        run_at: "2030-06-01T00:00:00Z".into(),
        action: action.into(),
        changes,
        draft_version: None,
    }
}

/// The publish of `draft`, as it was looked at, that is set for a day in 2030.
pub fn publish_of(draft: &Draft) -> NewSchedule {
    NewSchedule {
        draft_version: Some(draft.version),
        ..at("publish", None)
    }
}

/// An administrator saves `changes` as the draft of the item and sets them for a day in 2030.
pub async fn saved_for_later(env: &Env, coll: &str, id: Key, changes: Value) {
    let (revisions, sys) = (&env.services.revisions, Caller::system(None));
    let draft = revisions.save_draft(coll, id, &changes, &sys).await;
    draft.unwrap();
    let later = at("change", Some(changes));
    let set = revisions.schedule(coll, id, &later, &sys).await;
    set.unwrap();
}

/// How many versions, drafts and scheduled changes are kept for the key `id` of `coll`, whether the item is there or not.
pub async fn kept(env: &Env, coll: &str, id: Key) -> (i64, i64, i64) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM headla_revisions WHERE collection = $1 AND item_key = $2),
                (SELECT count(*) FROM headla_drafts WHERE collection = $1 AND item_key = $2),
                (SELECT count(*) FROM headla_schedules WHERE collection = $1 AND item_key = $2)",
    )
    .bind(coll)
    .bind(id.to_string())
    .fetch_one(&env.db.pool)
    .await
    .unwrap()
}
