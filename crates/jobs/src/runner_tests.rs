//! A worker that ended with an error starts again and runs the job it had taken (issue #86). The queue library ends a worker at the
//! first error, as when the database is away for a moment, and no job ran after that until Headla was started again.
//!
//! The look at the queue fails here on a row whose id the library cannot read, so nothing that other projects of the database share is
//! touched. Each wait also ends, and fails, as soon as the workers show that the thing waited for cannot come any more.

use super::*;
use crate::job::Job;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};

#[derive(Serialize, Deserialize)]
struct Letter;

impl Job for Letter {
    const NAME: &'static str = "test.letter";
}

/// The longest wait for a worker on a busy machine; a normal one ends as soon as `done` holds.
const LIMIT: Duration = Duration::from_secs(120);

/// Wait until `done` holds, while the workers are there.
async fn until(workers: &Workers, what: &str, mut done: impl FnMut() -> bool) {
    let started = Instant::now();
    while !done() {
        assert!(!workers.done.is_finished(), "{what}: the workers ended");
        assert!(started.elapsed() < LIMIT, "{what}: not in time");
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
}

#[tokio::test]
async fn a_worker_that_ended_with_an_error_starts_again_and_runs_the_job_it_had_taken() {
    headla_testkit::with_env(false, |env| async move {
        let name = headla_core::queue_name(Some(&env.schema));
        let queue = Queue::new(env.db.queue_pool(), name);
        assert!(hand_back(&queue, "nobody").await, "the database answers");

        // The first run never ends by itself: the first worker still has the job in hand when it ends.
        let runs = Arc::new(AtomicU32::new(0));
        let count = runs.clone();
        let registry = Registry::new().on::<Letter, _, _>(move |_, _| {
            let run = count.fetch_add(1, Ordering::SeqCst);
            async move {
                if run == 0 {
                    std::future::pending::<()>().await;
                }
                Ok(())
            }
        });
        let cfg = RunConfig {
            concurrency: 2,
            poll: Duration::from_millis(50),
            ..RunConfig::default()
        };
        let workers = start(&queue, Arc::new(registry), vec![], &cfg);
        let shown = || workers.name.lock().unwrap().clone();
        let first = shown();
        assert_eq!(workers.name(), first);
        queue.enqueue(&Letter).await.unwrap();
        until(&workers, "the first run", || {
            assert_eq!(shown(), first, "the worker ended before any error");
            runs.load(Ordering::SeqCst) == 1
        })
        .await;

        sqlx::query(
            "INSERT INTO apalis.jobs (job, id, job_type, status, max_attempts)
             VALUES ('{}'::bytea, $1, $2, 'Pending', 4)",
        )
        .bind(format!("unreadable {}", env.schema))
        .bind(queue.name())
        .execute(&env.db.pool)
        .await
        .unwrap();
        until(&workers, "a new worker", || shown() != first).await;
        let held: i64 = sqlx::query_scalar("SELECT count(*) FROM apalis.jobs WHERE lock_by = $1")
            .bind(&first)
            .fetch_one(&env.db.pool)
            .await
            .unwrap();
        assert_eq!(held, 0, "the jobs of the first worker went back first");

        sqlx::query("DELETE FROM apalis.jobs WHERE job_type = $1 AND id LIKE 'unreadable %'")
            .bind(queue.name())
            .execute(&env.db.pool)
            .await
            .unwrap();
        until(&workers, "the second run", || {
            runs.load(Ordering::SeqCst) == 2
        })
        .await;
        workers.stop().await;
    })
    .await;
}
