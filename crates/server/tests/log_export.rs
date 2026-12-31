//! The log export to an append-only file (issue #116; OWASP ASVS 5.0.0 V16.4.3: logs are sent to a
//! logically separate system; OWASP Logging Cheat Sheet, "Attacks on Logs"): every entry of the
//! activity list reaches the sink once, in order, also after a restart and after a crash between
//! the write and the offset; the retention keeps what was not exported; the security events go
//! to the same sink. The webhook is in `log_export_webhook.rs`.

mod common;

use common::capture::TURN;
use headla::export::events::EventQueue;
use headla_db::PgExport;
use headla_services::activity::export::run::{line_of, Exporter};
use headla_services::activity::export::sinks::file::FileSink;
use headla_services::activity::export::{Item, Sink};
use headla_testkit::{with_env, Env};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// A file of this test in the temporary folder.
fn file(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("headla-export-{name}-{}.jsonl", std::process::id()))
}

/// Add `n` entries to the activity list and say their ids.
async fn write(env: &Env, tag: &str, n: usize) -> Vec<i64> {
    let mut ids = vec![];
    for i in 0..n {
        let id: i64 = sqlx::query_scalar(
            "INSERT INTO headla_activity (action, user_id, collection, item, request_id)
             VALUES ('create', 'u1', 'articles', $1, $2) RETURNING id",
        )
        .bind(format!("{tag}-{i}"))
        .bind(format!("req-{tag}-{i}"))
        .fetch_one(&env.db.pool)
        .await
        .unwrap();
        ids.push(id);
    }
    ids
}

fn exporter(env: &Env, path: &Path, events: Option<Arc<EventQueue>>) -> Exporter {
    let sink: Arc<dyn Sink> = Arc::new(FileSink {
        path: path.to_path_buf(),
    });
    Exporter::new(PgExport { db: env.db.clone() }, vec![sink], events)
}

/// The lines of the file as JSON.
fn lines(path: &Path) -> Vec<Value> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

fn activity_ids(path: &Path) -> Vec<i64> {
    lines(path)
        .iter()
        .filter(|l| l["kind"] == "activity")
        .filter_map(|l| l["id"].as_i64())
        .collect()
}

#[tokio::test]
async fn entries_reach_the_file_once_in_order_also_after_a_restart() {
    with_env(true, |env| async move {
        let path = file("restart");
        let _ = std::fs::remove_file(&path);
        let first = write(&env, "a", 5).await;
        let all_before: i64 = sqlx::query_scalar("SELECT count(*) FROM headla_activity")
            .fetch_one(&env.db.pool)
            .await
            .unwrap();
        let one = exporter(&env, &path, None);
        assert_eq!(
            one.pass().await as i64,
            all_before,
            "everything that was there is sent"
        );
        assert_eq!(one.pass().await, 0, "and nothing is sent twice");
        // The process ends; a new one starts and goes on where the offset says.
        let later = write(&env, "b", 3).await;
        let two = exporter(&env, &path, None);
        assert_eq!(two.pass().await, 3, "only what is new");
        let ids = activity_ids(&path);
        assert_eq!(ids.len() as i64, all_before + 3);
        assert!(
            ids.windows(2).all(|w| w[0] < w[1]),
            "in order, no duplicates: {ids:?}"
        );
        assert!(first.iter().chain(&later).all(|id| ids.contains(id)));
        let entry = lines(&path)
            .into_iter()
            .find(|l| l["id"] == later[0])
            .unwrap();
        for (key, want) in [
            ("action", "create"),
            ("collection", "articles"),
            ("item", "b-0"),
            ("request", "req-b-0"),
            ("user", "u1"),
        ] {
            assert_eq!(entry[key], want, "{key} in {entry}");
        }
        assert!(
            entry["time"].as_str().is_some_and(|t| t.ends_with('Z')),
            "UTC: {entry}"
        );
        let _ = std::fs::remove_file(&path);
    })
    .await;
}

#[tokio::test]
async fn a_crash_between_the_write_and_the_offset_does_not_repeat_entries_in_the_file() {
    with_env(true, |env| async move {
        let path = file("crash");
        let _ = std::fs::remove_file(&path);
        write(&env, "c", 4).await;
        // The first process wrote the batch to the file and stopped before it moved the offset.
        let batch = PgExport { db: env.db.clone() }
            .take("file", 0, 200)
            .await
            .unwrap()
            .unwrap();
        let items: Vec<Item> = batch.entries.iter().map(line_of).collect();
        FileSink { path: path.clone() }
            .deliver(&items)
            .await
            .unwrap();
        drop(batch);
        let before = activity_ids(&path);
        assert!(!before.is_empty());
        // The next process finds the file ahead of the offset: nothing is written again, and the
        // offset catches up, so the retention is not held back.
        let next = exporter(&env, &path, None);
        assert_eq!(next.pass().await, 0);
        assert_eq!(activity_ids(&path), before, "no entry twice");
        let offset: i64 =
            sqlx::query_scalar("SELECT last_id FROM headla_export_offsets WHERE sink = 'file'")
                .fetch_one(&env.db.pool)
                .await
                .unwrap();
        assert_eq!(
            Some(offset),
            before.last().copied(),
            "the offset caught up with the file"
        );
        // A file ahead of the table (a restore, another installation) names an id no entry has: it moves
        // nothing, and the next entry still reaches the file (issue #422).
        let ahead = offset + 1000;
        let mut text = std::fs::read_to_string(&path).unwrap();
        text.push_str(&format!("{{\"kind\":\"activity\",\"id\":{ahead}}}\n"));
        std::fs::write(&path, text).unwrap();
        let new = write(&env, "after", 1).await;
        next.pass().await;
        assert_eq!(
            activity_ids(&path).last(),
            new.last(),
            "the next entry is sent"
        );
    })
    .await;
}

/// The ids left in the activity list.
async fn left(env: &Env) -> Vec<i64> {
    sqlx::query_scalar("SELECT id FROM headla_activity ORDER BY id")
        .fetch_all(&env.db.pool)
        .await
        .unwrap()
}

#[tokio::test]
async fn an_entry_waits_for_the_export_before_retention_may_remove_it() {
    with_env(true, |env| async move {
        sqlx::query("SELECT headla_forget_activity(now() + interval '1 hour')")
            .execute(&env.db.pool)
            .await
            .unwrap();
        let ids = write(&env, "old", 4).await;
        let activity = &env.repos.activity;
        // No sink has sent anything: with an exporter on, nothing may go, however old.
        let export = PgExport { db: env.db.clone() };
        let held = export.exported_to(&["file".into()]).await.unwrap();
        assert_eq!(held, 0, "a sink that never sent holds the retention at 0");
        assert_eq!(activity.forget_older_than(0, Some(held)).await.unwrap(), 0);
        assert_eq!(left(&env).await, ids);
        // A sink has sent the first two: those may go, the other two stay.
        let removed = activity.forget_older_than(0, Some(ids[1])).await.unwrap();
        assert_eq!(removed, 2, "the two that were exported");
        assert_eq!(
            left(&env).await,
            ids[2..],
            "the two not exported are still there"
        );
        // No exporter: the age alone decides, as before.
        assert_eq!(activity.forget_older_than(0, None).await.unwrap(), 2);
        assert!(left(&env).await.is_empty());
    })
    .await;
}

#[tokio::test]
async fn the_security_events_go_to_the_same_file_beside_the_activity_entries() {
    with_env(true, |env| async move {
        let path = file("events");
        let _ = std::fs::remove_file(&path);
        let queue = Arc::new(EventQueue::default());
        queue.push(
            "2026-11-26T10:00:00.000000Z",
            "authz_fail",
            "event=authz_fail path=/settings status=403",
        );
        queue.push(
            "2026-11-26T10:00:01.000000Z",
            "sys_connect_fail",
            "event=sys_connect_fail component=redis",
        );
        let sink = exporter(&env, &path, Some(queue.clone()));
        assert!(sink.pass().await >= 2);
        let events: Vec<Value> = lines(&path)
            .into_iter()
            .filter(|l| l["kind"] == "security")
            .collect();
        assert_eq!(events.len(), 2);
        assert_eq!(events[0]["event"], "authz_fail");
        assert_eq!(events[1]["event"], "sys_connect_fail");
        assert!(events[0]["seq"].as_u64() < events[1]["seq"].as_u64());
        assert_eq!(sink.pass().await, 0, "an event is sent once");
        assert!(
            queue.after(0, 10).is_empty(),
            "and forgotten when every sink has it"
        );
        let _ = std::fs::remove_file(&path);
    })
    .await;
}

#[tokio::test]
async fn the_log_layer_copies_the_security_events_whatever_the_error_log_shows() {
    use headla::logging::{subscriber_with, LogFormat};
    let turn = TURN.lock().await;
    let queue = Arc::new(EventQueue::default());
    let quiet = tracing_subscriber::EnvFilter::new("error");
    let guard = tracing::subscriber::set_default(subscriber_with(
        LogFormat::Text,
        quiet,
        std::io::sink,
        Some(queue.clone()),
    ));
    tracing::callsite::rebuild_interest_cache();
    headla::security::started("serve", true, true);
    headla::security::connect_failed("postgres", "refused\r\nWARN forged");
    tracing::warn!("not a security event");
    drop(guard);
    drop(turn);
    let copied = queue.after(0, 10);
    let names: Vec<String> = copied
        .iter()
        .map(|(_, l)| serde_json::from_str::<Value>(l).unwrap()["event"].to_string())
        .collect();
    assert_eq!(
        names,
        ["\"sys_startup\"", "\"sys_connect_fail\""],
        "{copied:?}"
    );
    assert!(
        copied
            .iter()
            .all(|(_, l)| !l.contains("\\nWARN forged") || l.contains("\\\\n")),
        "{copied:?}"
    );
}
