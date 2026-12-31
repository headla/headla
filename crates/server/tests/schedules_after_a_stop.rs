//! A scheduled change that was due while no server ran is made at the next start (issue #1856), by the job of the server.
//!
//! The closest test is `a_run_that_stops_in_the_middle_leaves_the_rest_to_the_next_and_none_is_made_twice` in
//! `crates/services/tests/schedule_stops.rs`. It cannot be extended: it calls the service itself, and no server starts there.

mod common;

use common::wait::{seen, until_async};
use headla::{jobs, start, Config};
use headla_core::items::revisions::NewSchedule;
use headla_core::{Caller, Key, Query};
use headla_jobs::RunConfig;
use serde_json::json;

const ITEM: Key = Key::Number(2);

/// The administrator of the demo project.
async fn admin(db: &headla_db::Db) -> Caller {
    let id = sqlx::query_scalar("SELECT id FROM headla_users WHERE email = 'admin@example.com'");
    Caller::system(Some(id.fetch_one(&db.pool).await.unwrap()))
}

#[tokio::test]
async fn an_unpublish_that_was_due_while_the_server_was_off_runs_at_the_next_start() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let config = Config::for_check(std::process::id(), "schedules_off", true).unwrap();
    // The first server sets the change and goes away; its workers never ran.
    let before = start(&config).await.unwrap();
    let who = admin(&before.db).await;
    let unpublish = NewSchedule {
        run_at: "2030-06-01T00:00:00Z".into(),
        action: "change".into(),
        changes: Some(json!({"status": "archived"})),
        draft_version: None,
    };
    let revisions = &before.services.revisions;
    let set = revisions.schedule("articles", ITEM, &unpublish, &who).await;
    set.unwrap();
    sqlx::query("UPDATE headla_schedules SET run_at = now() - interval '1 day'")
        .execute(&before.db.pool)
        .await
        .unwrap();
    before.db.pool.close().await;

    let next = start(&config).await.unwrap();
    let quick = RunConfig {
        poll: std::time::Duration::from_millis(200),
        ..RunConfig::default()
    };
    // What the ticker of the server queues each minute.
    let queued = jobs::queue(&next).enqueue(&jobs::PublishDue).await;
    queued.unwrap();
    let workers = jobs::run_with(&next, jobs::registry(&next), vec![], &quick);
    let revisions = &next.services.revisions;
    let state = until_async(30, || async {
        let all = revisions.schedules("articles", ITEM, &who).await.unwrap();
        seen(all[0].state.clone(), all[0].state != "pending")
    })
    .await;
    let whole = Query::default();
    let item = next.services.items.get("articles", ITEM, &whole, &who);
    let status = item.await.unwrap()["status"].clone();
    workers.stop().await;
    next.db.drop_schema().await;
    assert_eq!((state.as_str(), status), ("done", json!("archived")));
}
