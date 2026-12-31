//! The order of a stop after the web server (issue #1529): the workers take no new job once they are asked to stop, however slow a sink of
//! the log export is, and the last export has a time limit, which one stuck sink does not use up for the others (issue #1721). A web server
//! that ended by a panic is an error of the process.
//!
//! Closest tests: those of `log_export.rs`, which run the passes of an exporter without workers, and
//! `a_server_and_a_worker_stop_in_order_on_sigterm_as_on_ctrl_c` in `stopping.rs`, whose process has no sink that can be slow.

mod common;

use common::capture::capture;
use common::wait::{held, until_async};
use headla::jobs::queue_of;
use headla_db::PgExport;
use headla_jobs::{start, Job, Registry, RunConfig};
use headla_services::activity::export::run::Exporter;
use headla_services::activity::export::{Item, Sink};
use headla_testkit::with_env;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tokio::sync::Notify;
use tokio::time::timeout;

/// Longest a test waits.
const PATIENCE: Duration = Duration::from_secs(20);

#[derive(Serialize, Deserialize)]
struct Counted;

impl Job for Counted {
    const NAME: &'static str = "test.counted";
}

/// A sink that takes what it gets and never answers.
#[derive(Default)]
struct Stuck {
    asked: Notify,
}

#[async_trait::async_trait]
impl Sink for Stuck {
    fn name(&self) -> &'static str {
        "stuck"
    }

    async fn deliver(&self, _: &[Item]) -> Result<(), String> {
        self.asked.notify_one();
        std::future::pending().await
    }
}

/// A sink that takes everything.
#[derive(Default)]
struct Healthy {
    lines: Mutex<Vec<String>>,
}

#[async_trait::async_trait]
impl Sink for Healthy {
    fn name(&self) -> &'static str {
        "healthy"
    }

    async fn deliver(&self, items: &[Item]) -> Result<(), String> {
        let new = items.iter().map(|item| item.line.clone());
        self.lines.lock().unwrap().extend(new);
        Ok(())
    }
}

#[tokio::test]
async fn the_workers_stop_before_the_last_export_which_has_a_time_limit() {
    with_env(true, |env| async move {
        let queue = queue_of(&env.db);
        let runs = Arc::new(AtomicU32::new(0));
        let count = runs.clone();
        let registry = Registry::new().on::<Counted, _, _>(move |_, _| {
            count.fetch_add(1, Ordering::SeqCst);
            async { Ok(()) }
        });
        let quick = RunConfig {
            poll: Duration::from_millis(50),
            ..RunConfig::default()
        };
        let workers = start(&queue, Arc::new(registry), vec![], &quick);
        queue.enqueue(&Counted).await.unwrap();
        let ran = until_async(20, || async { held(runs.load(Ordering::SeqCst) == 1) }).await;
        assert!(ran, "the workers run jobs");
        // An entry of the activity list for the last pass to send.
        sqlx::query(
            "INSERT INTO headla_activity (action, user_id, collection, item) VALUES ('create', 'u1', 'articles', '1')",
        )
            .execute(&env.db.pool)
            .await
            .unwrap();
        let sink = Arc::new(Stuck::default());
        let healthy = Arc::new(Healthy::default());
        // The stuck one first: it must not keep the last entries from the other.
        let sinks: Vec<Arc<dyn Sink>> = vec![sink.clone(), healthy.clone()];
        let exporter = Exporter::new(PgExport { db: env.db.clone() }, sinks, None);
        let stop = headla::stop::in_background(Some(workers), Some(Arc::new(exporter)));
        let stop = tokio::spawn(stop);
        let asked = timeout(PATIENCE, sink.asked.notified()).await;
        asked.expect("the stop makes a last pass");
        queue.enqueue(&Counted).await.unwrap();
        let ended = timeout(PATIENCE, stop).await;
        ended.expect("a stuck sink holds the stop").unwrap();
        let runs = runs.load(Ordering::SeqCst);
        assert_eq!(runs, 1, "a job was taken during the last export");
        let lines = healthy.lines.lock().unwrap().clone();
        let entry = |line: &&String| line.contains(r#""collection":"articles""#);
        assert_eq!(lines.iter().filter(entry).count(), 1, "{lines:?}");
        let sent = PgExport { db: env.db.clone() };
        let left = sent.take("healthy", 0, 10).await.unwrap();
        assert!(left.is_none(), "the entry is sent again at the next start");
    })
    .await;
}

/// Issue #1721. Closest tests: those of `stopping.rs`, whose processes end with code 0; nothing from outside makes the task panic.
#[tokio::test]
async fn a_web_server_that_ended_by_a_panic_is_logged_and_an_error_of_the_process() {
    let (log, _guard) = capture().await;
    assert_eq!(headla::stop::code_of(tokio::spawn(async {})).await, 0);
    assert_eq!(log.text(), "");
    let broken = tokio::spawn(async { panic!("broken") });
    assert_eq!(headla::stop::code_of(broken).await, 1);
    let text = log.text();
    assert!(
        text.contains("ERROR") && text.contains("the web server"),
        "{text}"
    );
}
