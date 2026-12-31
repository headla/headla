//! Repeating jobs against real PostgreSQL: with two instances running, each tick
//! of a schedule is queued, and run, exactly once. The test waits for conditions with
//! timeouts and never for a fixed time (issue #107), and the schedules tick on a clock
//! the test moves, never on the wall clock (issue #558).

mod common;

use common::{fast, until_async, WAIT_SECS};
use headla_core::queue_name;
use headla_jobs::{start, Job, Queue, Registry, Schedule};
use headla_testkit::with_env;
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use tokio::sync::watch;

#[derive(Serialize, Deserialize)]
struct Beat;
impl Job for Beat {
    const NAME: &'static str = "test.beat";
}

/// The idempotency key of every tick that was queued, in order.
async fn tick_keys(env: &headla_testkit::Env, queue: &Queue) -> Vec<String> {
    sqlx::query_scalar(
        "SELECT idempotency_key FROM apalis.jobs WHERE job_type = $1 ORDER BY idempotency_key",
    )
    .bind(queue.name())
    .fetch_all(&env.db.pool)
    .await
    .unwrap()
}

/// What the unfinished jobs of the queue are held by, for the message of a failure: (status, locked by, run at, locked at).
async fn held(
    env: &headla_testkit::Env,
    queue: &Queue,
) -> Vec<(String, Option<String>, String, Option<String>)> {
    sqlx::query_as(
        "SELECT status, lock_by, run_at::text, lock_at::text FROM apalis.jobs WHERE job_type = $1 AND status <> 'Done'",
    )
    .bind(queue.name())
    .fetch_all(&env.db.pool)
    .await
    .unwrap_or_default()
}

/// A registry whose handler of `Beat` counts into `runs`.
fn counting(runs: &Arc<AtomicU32>) -> Arc<Registry> {
    let count = runs.clone();
    Arc::new(Registry::new().on::<Beat, _, _>(move |_, _| {
        let count = count.clone();
        async move {
            count.fetch_add(1, Ordering::SeqCst);
            Ok(())
        }
    }))
}

/// How many jobs of the queue are finished.
async fn finished(env: &headla_testkit::Env, queue: &Queue) -> i64 {
    sqlx::query_scalar("SELECT count(*) FROM apalis.jobs WHERE job_type = $1 AND status = 'Done'")
        .bind(queue.name())
        .fetch_one(&env.db.pool)
        .await
        .unwrap()
}

/// The test moves the instances' clock one second at a time and waits for that tick's job, so a
/// slow or instrumented build changes how long it waits, never what it sees. The keys must be
/// exactly the clock's seconds: a tick from the wall clock would carry today's time. The instances
/// stop only after every job is finished, so no job is cut off mid-run and run again.
#[tokio::test]
async fn a_scheduled_job_runs_once_per_tick_with_two_instances() {
    with_env(false, |env| async move {
        let queue = Queue::new(env.db.queue_pool(), queue_name(Some(&env.schema)));
        let runs = Arc::new(AtomicU32::new(0));
        let (clock, _) = watch::channel(0u64);
        // Two instances: each has its own workers, registry and ticker, on the same clock.
        let mut instances = vec![];
        for _ in 0..2 {
            let every_second = Schedule::new("beat", "* * * * * *", || Beat)
                .unwrap()
                .with_ticks(clock.subscribe());
            instances.push(start(&queue, counting(&runs), vec![every_second], &fast()));
        }
        for second in 1..=3u64 {
            clock.send_replace(second);
            let key = format!("beat@{second}");
            let queued =
                until_async(|| async { tick_keys(&env, &queue).await.contains(&key) }).await;
            assert!(
                queued,
                "the tick of second {second} was not queued in {WAIT_SECS} seconds"
            );
        }
        let all_done = until_async(|| async { finished(&env, &queue).await == 3 }).await;
        let rows = held(&env, &queue).await;
        for workers in instances {
            workers.stop().await;
        }
        assert!(
            all_done,
            "the three ticks did not finish in {WAIT_SECS} seconds: runs {}, rows {rows:?}",
            runs.load(Ordering::SeqCst)
        );
        let keys = tick_keys(&env, &queue).await;
        assert_eq!(
            keys,
            ["beat@1", "beat@2", "beat@3"],
            "each tick was queued once"
        );
        assert_eq!(runs.load(Ordering::SeqCst), 3, "and ran once");
    })
    .await;
}
