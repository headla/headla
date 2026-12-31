//! Helpers of the tests of the stored security events (`log_export_security*.rs`, issues #122 and #422): a file
//! sink in a folder of its own, queued events, the lines the file holds, the rows the table holds, and a database
//! that refuses to store events while the test says so.

#![allow(dead_code)]

use async_trait::async_trait;
use headla::export::events::EventQueue;
use headla_core::{ApiError, ApiResult};
use headla_db::{ExportBatch, ExportRepository, PgExport, SecurityBatchOps, SecurityEvent};
use headla_services::activity::export::run::{security_item, Exporter};
use headla_services::activity::export::sinks::file::FileSink;
use headla_services::activity::export::Sink;
use headla_testkit::Env;
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

/// A folder of this test in the temporary folder; the file of a test is in it.
pub fn folder(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("headla-security-{name}-{}", std::process::id()))
}

/// Queue `n` events whose messages end in `<tag>-<i>`.
pub fn push(queue: &EventQueue, n: usize, tag: &str) {
    for i in 0..n {
        queue.push(
            "2026-12-05T10:00:00.000000Z",
            "authz_fail",
            &format!("event=authz_fail {tag}-{i}"),
        );
    }
}

/// Writes `events` (a batch of stored security events) to the file at `path`, as the file sink sends them.
pub async fn write_events(events: &[SecurityEvent], path: &Path) {
    let items: Vec<_> = events.iter().map(security_item).collect();
    FileSink {
        path: path.to_path_buf(),
    }
    .deliver(&items)
    .await
    .unwrap();
}

/// An exporter to a file sink at `path`, over the test's database.
pub fn exporter(env: &Env, path: &Path, events: Option<Arc<EventQueue>>) -> Exporter {
    exporter_over(PgExport { db: env.db.clone() }, path, events)
}

/// An exporter to a file sink at `path`, over `export`.
pub fn exporter_over(
    export: impl ExportRepository + 'static,
    path: &Path,
    events: Option<Arc<EventQueue>>,
) -> Exporter {
    let sink: Arc<dyn Sink> = Arc::new(FileSink {
        path: path.to_path_buf(),
    });
    Exporter::new(export, vec![sink], events)
}

/// The security lines of the file as JSON, in the order they were written.
pub fn security_lines(path: &Path) -> Vec<Value> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .map(|l| serde_json::from_str::<Value>(l).unwrap())
        .filter(|l| l["kind"] == "security")
        .collect()
}

/// How many security events the table holds.
pub async fn stored(env: &Env) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM headla_security_events")
        .fetch_one(&env.db.pool)
        .await
        .unwrap()
}

/// The stored security events as JSON, in order.
pub async fn stored_lines(env: &Env) -> Vec<Value> {
    let lines: Vec<String> =
        sqlx::query_scalar("SELECT line FROM headla_security_events ORDER BY id")
            .fetch_all(&env.db.pool)
            .await
            .unwrap();
    lines
        .iter()
        .map(|l| serde_json::from_str(l).unwrap())
        .collect()
}

/// The PostgreSQL export, except that storing security events fails while `refuse` is set (a database that is
/// down or refuses the write).
#[derive(Clone)]
pub struct Refusing {
    pub db: PgExport,
    pub refuse: Arc<AtomicBool>,
}

/// An exporter to a file sink in the folder `name`, over a database that refuses while `refuse` is set, with
/// the security events of this thread's log going into `queue`. The log turn is held while it lives.
pub struct Refused {
    pub sink: Exporter,
    pub queue: Arc<EventQueue>,
    pub refuse: Arc<AtomicBool>,
    pub dir: PathBuf,
    // Fields drop in this order: the subscriber goes before the turn is given back.
    _log: tracing::subscriber::DefaultGuard,
    _turn: tokio::sync::MutexGuard<'static, ()>,
}

/// Set up a `Refused` exporter that refuses at first; only errors are logged, into nowhere.
pub async fn refused(env: &Env, name: &str) -> Refused {
    use headla::logging::{subscriber_with, LogFormat};
    let turn = super::capture::TURN.lock().await;
    let queue = Arc::new(EventQueue::default());
    let quiet = tracing_subscriber::EnvFilter::new("error");
    let log = tracing::subscriber::set_default(subscriber_with(
        LogFormat::Text,
        quiet,
        std::io::sink,
        Some(queue.clone()),
    ));
    tracing::callsite::rebuild_interest_cache();
    let refuse = Arc::new(AtomicBool::new(true));
    let db = Refusing {
        db: PgExport { db: env.db.clone() },
        refuse: refuse.clone(),
    };
    let dir = folder(name);
    let _ = std::fs::remove_dir_all(&dir);
    let sink = exporter_over(db, &dir.join("events.jsonl"), Some(queue.clone()));
    Refused {
        sink,
        queue,
        refuse,
        dir,
        _log: log,
        _turn: turn,
    }
}

#[async_trait]
impl ExportRepository for Refusing {
    async fn take(
        &self,
        sink: &str,
        floor: i64,
        limit: i64,
    ) -> ApiResult<Option<Box<dyn ExportBatch>>> {
        ExportRepository::take(&self.db, sink, floor, limit).await
    }

    async fn exported_to(&self, sinks: &[String]) -> ApiResult<i64> {
        ExportRepository::exported_to(&self.db, sinks).await
    }

    async fn append_security(&self, lines: &[String]) -> ApiResult<()> {
        if self.refuse.load(Ordering::SeqCst) {
            return Err(ApiError::Internal("the database refuses".into()));
        }
        ExportRepository::append_security(&self.db, lines).await
    }

    async fn take_security(
        &self,
        sink: &str,
        floor: i64,
        limit: i64,
    ) -> ApiResult<Option<Box<dyn SecurityBatchOps>>> {
        ExportRepository::take_security(&self.db, sink, floor, limit).await
    }

    async fn forget_security(&self, sinks: &[String]) -> ApiResult<i64> {
        ExportRepository::forget_security(&self.db, sinks).await
    }
}
