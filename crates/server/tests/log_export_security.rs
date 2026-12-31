//! The security events of the log export are stored before they are sent (issue #122; OWASP ASVS 5.0.0
//! V16.4.3; OWASP Logging Cheat Sheet, "Attacks on Logs"): an event survives a killed exporter and reaches
//! the sink once, in order, after the restart; a crash between the write and the offset repeats nothing in
//! the file; the stored events cannot be changed by the application and go only once every sink has them.
//!
//! The closest existing tests are in `log_export.rs`: `entries_reach_the_file_once_in_order_also_after_a_restart`
//! (the same restart for the activity list) and `the_security_events_go_to_the_same_file_beside_the_activity_entries`
//! (the events in one pass). They keep the queue in memory, so they cannot show a kill; these tests need a
//! database that holds the events, which is why they are new, and they use the same helpers.

mod common;

use common::security::{
    exporter, folder, push, refused, security_lines, stored, stored_lines, write_events,
};
use headla::export::events::EventQueue;
use headla_db::PgExport;
use headla_testkit::with_env;
use serde_json::Value;
use std::sync::atomic::Ordering;
use std::sync::Arc;

#[tokio::test]
async fn an_event_is_stored_before_it_is_sent_and_reaches_the_file_once_after_a_restart() {
    with_env(true, |env| async move {
        let dir = folder("restart");
        let _ = std::fs::remove_dir_all(&dir);
        // The file's folder does not exist yet, so the first process cannot send.
        let path = dir.join("events.jsonl");
        let queue = Arc::new(EventQueue::default());
        push(&queue, 3, "a");
        let first = exporter(&env, &path, Some(queue.clone()));
        assert_eq!(first.pass().await, 0, "the sink refuses");
        assert_eq!(
            stored(&env).await,
            3,
            "the events are stored before the send"
        );
        assert!(queue.after(0, 10).is_empty(), "and left the queue");
        assert!(
            stored_lines(&env)
                .await
                .iter()
                .all(|l| l.get("seq").is_none()),
            "a stored line holds no order of its process (issue #422)"
        );
        // The first process ends here. The next one finds the folder and goes on from the database.
        std::fs::create_dir_all(&dir).unwrap();
        let second = exporter(&env, &path, None);
        second.pass().await;
        let got = security_lines(&path);
        let texts: Vec<&str> = got.iter().filter_map(|l| l["message"].as_str()).collect();
        assert_eq!(texts.len(), 3, "the three stored events, once: {got:?}");
        assert!(texts.iter().all(|t| t.contains("a-")));
        assert!(
            got.windows(2)
                .all(|w| w[0]["seq"].as_i64() < w[1]["seq"].as_i64()),
            "in order: {got:?}"
        );
        assert!(
            got.iter().all(|l| l["seq"].as_i64().is_some_and(|s| s > 0)),
            "each line has its stored order as seq"
        );
        assert!(
            got.iter().all(|l| l["stored"] == true),
            "and says so, so the file's floor never reads an older line's order"
        );
        let _ = std::fs::remove_dir_all(&dir);
    })
    .await;
}

#[tokio::test]
async fn a_crash_between_the_security_write_and_its_offset_repeats_nothing_in_the_file() {
    with_env(true, |env| async move {
        let dir = folder("crash");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("events.jsonl");
        let db = PgExport { db: env.db.clone() };
        db.append_security(&[
            "{\"kind\":\"security\",\"event\":\"c-1\"}".into(),
            "{\"kind\":\"security\",\"event\":\"c-2\"}".into(),
        ])
        .await
        .unwrap();
        // The first process wrote the batch to the file and stopped before it moved the offset.
        let batch = db.take_security("file", 0, 200).await.unwrap().unwrap();
        write_events(&batch.events, &path).await;
        drop(batch);
        let before = security_lines(&path);
        assert_eq!(before.len(), 2);
        // The next process finds the file ahead of the offset: nothing is written again, and the offset
        // catches up with the file.
        let next = exporter(&env, &path, None);
        next.pass().await;
        assert_eq!(security_lines(&path), before, "no event twice");
        let offset: i64 = sqlx::query_scalar(
            "SELECT last_id FROM headla_export_offsets WHERE sink = 'security:file'",
        )
        .fetch_one(&env.db.pool)
        .await
        .unwrap();
        assert_eq!(Some(offset), before.last().and_then(|l| l["seq"].as_i64()));
        let _ = std::fs::remove_dir_all(&dir);
    })
    .await;
}

#[tokio::test]
async fn a_queued_event_is_stored_long_before_the_next_timed_pass() {
    with_env(true, |env| async move {
        let dir = folder("wake");
        let _ = std::fs::remove_dir_all(&dir);
        let queue = Arc::new(EventQueue::default());
        let sink = Arc::new(exporter(
            &env,
            &dir.join("events.jsonl"),
            Some(queue.clone()),
        ));
        let task = sink.clone().spawn(std::time::Duration::from_secs(60));
        // The first pass is over and the exporter waits for its timer (a minute) when the event comes.
        tokio::time::sleep(std::time::Duration::from_millis(300)).await;
        push(&queue, 1, "w");
        let mut waited = 0;
        while stored(&env).await == 0 && waited < 3000 {
            tokio::time::sleep(std::time::Duration::from_millis(50)).await;
            waited += 50;
        }
        sink.stopped.store(true, Ordering::Relaxed);
        task.abort();
        assert_eq!(stored(&env).await, 1, "the event woke the exporter");
        assert!(waited < 1000, "and was stored at once: {waited} ms");
    })
    .await;
}

#[tokio::test]
async fn the_stored_events_cannot_be_changed_by_the_application() {
    with_env(true, |env| async move {
        PgExport { db: env.db.clone() }
            .append_security(&["{\"kind\":\"security\"}".to_string()])
            .await
            .unwrap();
        for sql in [
            "UPDATE headla_security_events SET line = 'forged'",
            "DELETE FROM headla_security_events",
            "TRUNCATE headla_security_events",
        ] {
            let err = sqlx::query(sql).execute(&env.db.pool).await.unwrap_err();
            assert!(err.to_string().contains("append-only"), "{sql}: {err}");
        }
        assert_eq!(stored(&env).await, 1, "nothing changed");
    })
    .await;
}

#[tokio::test]
async fn a_stored_event_goes_only_once_every_sink_has_it() {
    with_env(true, |env| async move {
        let db = PgExport { db: env.db.clone() };
        db.append_security(&[
            "{\"kind\":\"security\",\"event\":\"one\"}".into(),
            "{\"kind\":\"security\",\"event\":\"two\"}".into(),
        ])
        .await
        .unwrap();
        let dir = folder("forget");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("events.jsonl");
        // The file sink has both; a sink that never sent holds them.
        let batch = db.take_security("file", 0, 200).await.unwrap().unwrap();
        write_events(&batch.events, &path).await;
        batch.commit().await.unwrap();
        let held = db
            .forget_security(&["file".into(), "never-sent".into()])
            .await
            .unwrap();
        assert_eq!(held, 0, "a sink that never sent holds every event");
        assert_eq!(stored(&env).await, 2);
        let removed = db.forget_security(&["file".into()]).await.unwrap();
        assert_eq!(removed, 2, "what the file has is removed");
        assert_eq!(stored(&env).await, 0);
        let _ = std::fs::remove_dir_all(&dir);
    })
    .await;
}

#[tokio::test]
async fn a_queue_that_overflows_while_the_database_refuses_is_announced_as_an_event() {
    with_env(true, |env| async move {
        let rig = refused(&env, "dropped").await;
        // The database refuses while more events come than the queue keeps: they wait, then the oldest five go.
        let capacity = headla_services::activity::export::events::CAPACITY;
        push(&rig.queue, capacity, "e");
        rig.sink.pass().await;
        push(&rig.queue, 5, "late");
        rig.sink.pass().await;
        assert_eq!(stored(&env).await, 0, "nothing was stored while refused");
        // The database works again: the queue is stored, and the drop is announced once.
        rig.refuse.store(false, Ordering::SeqCst);
        for _ in 0..3 {
            rig.sink.pass().await;
        }
        let dir = rig.dir.clone();
        drop(rig);
        let lines = stored_lines(&env).await;
        let messages: Vec<&str> = lines.iter().filter_map(|l| l["message"].as_str()).collect();
        assert_eq!(messages[0], "event=authz_fail e-5", "the five oldest went");
        assert!(
            messages.contains(&"event=authz_fail late-4"),
            "the newest stay"
        );
        assert!(!messages.contains(&"event=authz_fail e-4"));
        let announced: Vec<&Value> = lines
            .iter()
            .filter(|v| v["event"] == "log_events_dropped")
            .collect();
        assert_eq!(announced.len(), 1, "one announcement: {announced:?}");
        assert!(
            announced[0]["message"]
                .as_str()
                .is_some_and(|m| m.contains("dropped=5")),
            "{}",
            announced[0]
        );
        let _ = std::fs::remove_dir_all(&dir);
    })
    .await;
}
