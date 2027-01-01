//! A worker whose look at the queue failed starts again when the database answers (issue #86). The queue library ends a worker at the
//! first error, and no job ran after that until Headla was started again.
//!
//! A file of its own: the closest test, `slow_fetch.rs`, makes a look slow, which the library survives; here the look fails.

mod common;

use common::{counting, fast, queue, until_async, Flaky};
use headla_jobs::start;
use headla_testkit::with_env;
use std::sync::atomic::Ordering;

#[tokio::test]
async fn a_worker_starts_again_after_the_database_was_away() {
    with_env(false, |env| async move {
        let queue = queue(&env);
        let (runs, registry) = counting(|| Ok(()));
        let workers = start(&queue, registry, vec![], &fast());
        queue.enqueue(&Flaky { fail_times: 0 }).await.unwrap();
        assert!(until_async(|| async { runs.load(Ordering::SeqCst) == 1 }).await);
        let first = workers.name();

        // Each look fails while the table has another name.
        let away = "ALTER TABLE apalis.jobs RENAME TO jobs_away";
        sqlx::query(away).execute(&env.db.pool).await.unwrap();
        tokio::time::sleep(fast().poll * 20).await;
        let back = "ALTER TABLE apalis.jobs_away RENAME TO jobs";
        sqlx::query(back).execute(&env.db.pool).await.unwrap();

        queue.enqueue(&Flaky { fail_times: 0 }).await.unwrap();
        let ran = until_async(|| async { runs.load(Ordering::SeqCst) == 2 }).await;
        let second = workers.name();
        workers.stop().await;
        assert!(ran, "no job ran after the database came back");
        assert_ne!(first, second, "a worker that starts again has a new name");
    })
    .await;
}
