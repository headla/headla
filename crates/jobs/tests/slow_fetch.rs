//! A worker goes on looking at the queue after a look that took longer than the pause between two looks (issue #1329). The queue
//! library lost its wake-up then: on a busy database a worker did nothing until its next heartbeat, up to 30 seconds later, and
//! every job queued meanwhile waited.
//!
//! A file of its own: the closest test, `a_delayed_job_waits_and_a_key_queues_it_once` in `queue.rs`, also waits for a job that is queued
//! while the worker is idle, but its body is at the length limit of a function and must not run beside a locked table.

mod common;

use common::{counting, fast, queue, until_async, until_within, Flaky};
use headla_jobs::start;
use headla_testkit::with_env;
use std::sync::atomic::Ordering;

/// How long the job may take to start: well under the 30 seconds of a heartbeat, which wakes a worker that stopped looking.
const START_SECS: u64 = 15;

#[tokio::test]
async fn a_worker_whose_look_at_the_queue_was_slow_runs_the_next_job_at_once() {
    with_env(false, |env| async move {
        let queue = queue(&env);
        let (runs, registry) = counting(|| Ok(()));
        let workers = start(&queue, registry, vec![], &fast());
        // The first job proves that the worker is up and looking.
        queue.enqueue(&Flaky { fail_times: 0 }).await.unwrap();
        assert!(until_async(|| async { runs.load(Ordering::SeqCst) == 1 }).await);
        // The next look waits for this lock, ten times as long as the pause between two looks.
        let mut slow = env.db.pool.begin().await.unwrap();
        sqlx::query("LOCK TABLE apalis.jobs IN ACCESS EXCLUSIVE MODE")
            .execute(&mut *slow)
            .await
            .unwrap();
        tokio::time::sleep(fast().poll * 10).await;
        slow.rollback().await.unwrap();
        // The slow look has ended (it found nothing) and the worker is idle again.
        tokio::time::sleep(fast().poll * 10).await;
        queue.enqueue(&Flaky { fail_times: 0 }).await.unwrap();
        let ran = until_within(START_SECS, || async { runs.load(Ordering::SeqCst) == 2 }).await;
        workers.stop().await;
        assert!(
            ran,
            "the worker stopped looking at the queue after a slow look"
        );
    })
    .await;
}
