//! A worker whose look at the queue failed starts again (issue #86). The queue library ends a worker at the first error, as when the
//! database is away for a moment, and no job ran after that until Headla was started again.
//!
//! A file of its own: the closest test, `slow_fetch.rs`, makes a look slow, which the library survives; here the look fails. It fails
//! on a row whose id the library cannot read, so nothing that other projects of the database share is touched.

mod common;

use common::{fast, queue, until, until_async, Flaky};
use headla_jobs::{start, Registry};
use headla_testkit::with_env;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

#[tokio::test]
async fn a_worker_that_ended_with_an_error_starts_again_and_runs_the_job_it_had_taken() {
    with_env(false, |env| async move {
        let queue = queue(&env);
        let runs = Arc::new(AtomicU32::new(0));
        let count = runs.clone();
        // The first run never ends by itself: the first worker still has the job in hand when it ends.
        let registry = Registry::new().on::<Flaky, _, _>(move |_, _| {
            let run = count.fetch_add(1, Ordering::SeqCst);
            async move {
                if run == 0 {
                    std::future::pending::<()>().await;
                }
                Ok(())
            }
        });
        let workers = start(&queue, Arc::new(registry), vec![], &fast());
        let first = workers.name();
        queue.enqueue(&Flaky { fail_times: 0 }).await.unwrap();
        until(|| runs.load(Ordering::SeqCst) == 1).await;

        sqlx::query(
            "INSERT INTO apalis.jobs (job, id, job_type, status, max_attempts)
             VALUES ('{}'::bytea, $1, $2, 'Pending', 4)",
        )
        .bind(format!("unreadable {}", env.schema))
        .bind(queue.name())
        .execute(&env.db.pool)
        .await
        .unwrap();
        let again = until_async(|| async { workers.name() != first }).await;
        assert!(again, "no new worker started after {first} ended");
        sqlx::query("DELETE FROM apalis.jobs WHERE job_type = $1 AND id LIKE 'unreadable %'")
            .bind(queue.name())
            .execute(&env.db.pool)
            .await
            .unwrap();

        // Without the hand-back the job stays locked by the first worker for minutes, longer than this wait.
        let ran = until_async(|| async { runs.load(Ordering::SeqCst) == 2 }).await;
        workers.stop().await;
        assert!(ran, "the job the first worker had taken never ran again");
    })
    .await;
}
