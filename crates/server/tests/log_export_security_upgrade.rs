//! A file sink whose last lines do not match the stored security events skips none of them (issue #422): a file
//! written before the events were stored holds the order of its process, and a file ahead of the table (a database
//! restore, a reset sequence, two installations writing to one file) holds ids that do not exist yet. Neither may
//! move the offset past an event, since the removal of sent events would then delete it unsent.
//!
//! The closest existing test is `a_crash_between_the_security_write_and_its_offset_repeats_nothing_in_the_file`
//! in `log_export_security.rs`: it trusts a file ahead of the offset and checks that nothing is written again.
//! These cases need the opposite answer (everything is written), from files that test cannot make, and that file
//! is near its size limit; so they are new, with the same helpers.

mod common;

use common::security::{exporter, folder, security_lines};
use headla_db::PgExport;
use headla_testkit::{with_env, Env};
use std::path::Path;

async fn offset(env: &Env) -> i64 {
    sqlx::query_scalar("SELECT last_id FROM headla_export_offsets WHERE sink = 'security:file'")
        .fetch_one(&env.db.pool)
        .await
        .unwrap()
}

/// The highest id the table has given (its rows go once sent, so `max(id)` would not say).
async fn max_id(env: &Env) -> i64 {
    sqlx::query_scalar("SELECT last_value FROM headla_security_events_id_seq")
        .fetch_one(&env.db.pool)
        .await
        .unwrap()
}

fn events(path: &Path) -> Vec<String> {
    security_lines(path)
        .iter()
        .filter_map(|l| l["event"].as_str().map(String::from))
        .collect()
}

async fn store(db: &PgExport, names: &[&str]) {
    let lines: Vec<String> = names
        .iter()
        .map(|n| format!("{{\"kind\":\"security\",\"event\":\"{n}\"}}"))
        .collect();
    db.append_security(&lines).await.unwrap();
}

#[tokio::test]
async fn a_file_from_before_the_upgrade_or_ahead_of_the_table_skips_no_stored_event() {
    with_env(true, |env| async move {
        let dir = folder("upgrade");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("events.jsonl");
        // The file of the version before: security lines with the order of their process, far above any stored id.
        std::fs::write(
            &path,
            "{\"kind\":\"security\",\"seq\":741,\"event\":\"old\"}\n{\"kind\":\"security\",\"seq\":742,\"event\":\"old\"}\n",
        )
        .unwrap();
        let db = PgExport { db: env.db.clone() };
        store(&db, &["u-1", "u-2", "u-3"]).await;
        let sink = exporter(&env, &path, None);
        sink.pass().await;
        assert_eq!(events(&path), ["old", "old", "u-1", "u-2", "u-3"], "every stored event reaches the file");
        assert_eq!(offset(&env).await, max_id(&env).await);
        // A file ahead of the table: its last stored line names an id that no row has (yet).
        let ahead = max_id(&env).await + 500;
        let line = format!("{{\"kind\":\"security\",\"seq\":{ahead},\"stored\":true,\"event\":\"elsewhere\"}}\n");
        let mut text = std::fs::read_to_string(&path).unwrap();
        text.push_str(&line);
        std::fs::write(&path, text).unwrap();
        sink.pass().await;
        assert!(offset(&env).await <= max_id(&env).await, "the offset never passes the table");
        store(&db, &["n-1"]).await;
        sink.pass().await;
        assert_eq!(events(&path).last().map(String::as_str), Some("n-1"), "a later event is not skipped");
        assert_eq!(offset(&env).await, max_id(&env).await);
        let _ = std::fs::remove_dir_all(&dir);
    })
    .await;
}
