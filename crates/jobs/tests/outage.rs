//! A worker whose look at the queue failed starts again (issue #86). The queue library ends a worker at the first error, as when the
//! database is away for a moment, and no job ran after that until Headla was started again.
//!
//! A file of its own: the closest test, `slow_fetch.rs`, makes a look slow, which the library survives; here the look fails. It fails
//! on a row whose id the library cannot read, so nothing that other projects of the database share is touched.

mod common;

use common::{counting, fast, queue, until_async, Flaky};
use headla_jobs::start;
use headla_testkit::with_env;
use std::sync::atomic::Ordering;

#[tokio::test]
async fn a_worker_that_ended_with_an_error_starts_again_and_runs_the_job_it_had_taken() {
    with_env(false, |env| async move {
        let queue = queue(&env);
        let (runs, registry) = counting(|| Ok(()));
        // Both rows wait before the worker starts, so its first look takes both: the job is then in the hand of a worker that ended.
        queue.enqueue(&Flaky { fail_times: 0 }).await.unwrap();
        sqlx::query(
            "INSERT INTO apalis.jobs (job, id, job_type, status, max_attempts)
             VALUES ('{}'::bytea, $1, $2, 'Pending', 4)",
        )
        .bind(format!("unreadable {}", env.schema))
        .bind(queue.name())
        .execute(&env.db.pool)
        .await
        .unwrap();

        let workers = start(&queue, registry, vec![], &fast());
        let first = workers.name();
        let again = until_async(|| async { workers.name() != first }).await;
        assert!(again, "no new worker started after {first} ended");
        sqlx::query("DELETE FROM apalis.jobs WHERE job_type = $1 AND id LIKE 'unreadable %'")
            .bind(queue.name())
            .execute(&env.db.pool)
            .await
            .unwrap();

        let ran = until_async(|| async { runs.load(Ordering::SeqCst) == 1 }).await;
        workers.stop().await;
        assert!(ran, "the job the first worker had taken never ran");
    })
    .await;
}
