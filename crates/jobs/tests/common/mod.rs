//! Shared by the job tests: a job that can be made to fail, quick settings and a
//! look at the queue's rows. Each test file uses some of it.

#![allow(dead_code)]

use headla_core::queue_name;
use headla_jobs::{Backoff, Job, JobError, Queue, Registry, RunConfig};
use serde::{Deserialize, Serialize};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// A job that a handler can make fail a number of times.
#[derive(Serialize, Deserialize)]
pub struct Flaky {
    pub fail_times: u32,
}

impl Job for Flaky {
    const NAME: &'static str = "test.flaky";
    const MAX_ATTEMPTS: u32 = 4;
}

/// A job that does nothing: it marks the end of a quiet spell (see [`quiet_spell`]).
#[derive(Serialize, Deserialize)]
pub struct Marker;

impl Job for Marker {
    const NAME: &'static str = "test.marker";
    const MAX_ATTEMPTS: u32 = 1;
}

/// `registry` with a handler of [`Marker`], so a test can end a quiet spell with [`quiet_spell`].
pub fn marked(registry: Registry) -> Registry {
    registry.on::<Marker, _, _>(|_, _| async { Ok(()) })
}

/// A registry whose handler of [`Flaky`] counts its runs and ends each with `end()`, and the count beside it.
pub fn counting(end: fn() -> Result<(), JobError>) -> (Arc<AtomicU32>, Arc<Registry>) {
    let runs = Arc::new(AtomicU32::new(0));
    let count = runs.clone();
    let registry = Registry::new().on::<Flaky, _, _>(move |_, _| {
        let count = count.clone();
        async move {
            count.fetch_add(1, Ordering::SeqCst);
            end()
        }
    });
    (runs, Arc::new(marked(registry)))
}

/// How many jobs the Jobs page shows in `state`, of the job named `name` when one is given.
pub async fn count(env: &headla_testkit::Env, state: &str, name: Option<&str>) -> i64 {
    let filter = headla_core::JobFilter {
        state: Some(state.into()),
        name: name.map(Into::into),
        limit: 1,
        ..Default::default()
    };
    env.repos
        .jobs
        .list(&filter)
        .await
        .map(|(_, n)| n)
        .unwrap_or(-1)
}

/// The longest any wait of the job tests lasts, in seconds. A wait ends at once when its condition holds, so a normal run takes
/// no longer; the limit only has to outlast a busy machine (issue #1108).
pub const WAIT_SECS: u64 = 120;

/// A quiet spell that proves the workers had their chance to run a job again, instead of sleeping a fixed time (issue #998):
/// a [`Marker`] is queued to run after the longest back-off of [`fast`], and the spell ends once a worker has run it and no job
/// is queued or running. A run the workers would have started by themselves was due before the marker, so it has happened
/// (or still shows as queued or running) by then, however slow the machine. The registry must handle [`Marker`] ([`marked`]).
pub async fn quiet_spell(env: &headla_testkit::Env, queue: &Queue) {
    if let Err(report) = quiet_spell_within(env, queue, WAIT_SECS).await {
        panic!("{report}");
    }
}

/// [`quiet_spell`] with its own limit (in seconds); when the limit runs out, the report names the state of the marker and of
/// every job (name, state, attempts), so a failure shows its cause.
pub async fn quiet_spell_within(
    env: &headla_testkit::Env,
    queue: &Queue,
    secs: u64,
) -> Result<(), String> {
    queue
        .enqueue_in(&Marker, fast().backoff.max)
        .await
        .expect("the marker is queued");
    let over = until_within(secs, || async {
        count(env, "done", Some(Marker::NAME)).await == 1
            && count(env, "queued", None).await == 0
            && count(env, "running", None).await == 0
    })
    .await;
    if over {
        return Ok(());
    }
    Err(format!(
        "the workers did not run the marker and leave nothing waiting within {secs} seconds; jobs: {}",
        jobs_report(env).await
    ))
}

/// Every job of the queue as "name state, N attempt(s)", joined with "; ".
pub async fn jobs_report(env: &headla_testkit::Env) -> String {
    let filter = headla_core::JobFilter {
        limit: 100,
        ..Default::default()
    };
    let jobs = env.repos.jobs.list(&filter).await.map(|(jobs, _)| jobs);
    jobs_summary(jobs)
}

/// [`jobs_report`] of the result of the list query: the jobs, or the text of the error that hid them.
pub fn jobs_summary<E: std::fmt::Display>(jobs: Result<Vec<headla_core::JobInfo>, E>) -> String {
    match jobs {
        Ok(jobs) => jobs
            .iter()
            .map(|j| {
                let plural = if j.attempts == 1 { "" } else { "s" };
                format!("{} {}, {} attempt{plural}", j.name, j.state, j.attempts)
            })
            .collect::<Vec<_>>()
            .join("; "),
        Err(e) => format!("the jobs could not be listed: {e}"),
    }
}

/// Short waits, so a test takes seconds.
pub fn fast() -> RunConfig {
    RunConfig {
        concurrency: 2,
        backoff: Backoff {
            base: Duration::from_millis(30),
            max: Duration::from_millis(200),
        },
        poll: Duration::from_millis(50),
        // A stop waits for a running job to finish, as long as a busy machine needs; a test with a job that never ends sets a short one.
        grace: Duration::from_secs(WAIT_SECS),
    }
}

/// (status, attempts, max attempts) of every job of the queue.
pub async fn rows(env: &headla_testkit::Env, queue: &Queue) -> Vec<(String, i32, i32)> {
    sqlx::query_as(
        "SELECT status, attempts, max_attempts FROM apalis.jobs WHERE job_type = $1 ORDER BY id",
    )
    .bind(queue.name())
    .fetch_all(&env.db.pool)
    .await
    .unwrap_or_default()
}

/// A queue on this test's own schema.
pub fn queue(env: &headla_testkit::Env) -> Queue {
    Queue::new(env.db.queue_pool(), queue_name(Some(&env.schema)))
}

/// Wait until `done` holds, at most [`WAIT_SECS`] seconds.
pub async fn until(mut done: impl FnMut() -> bool) {
    until_async(|| std::future::ready(done())).await;
}

/// Wait until the async `done` holds, at most [`WAIT_SECS`] seconds. True when it held in time.
pub async fn until_async<F, Fut>(done: F) -> bool
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = bool>,
{
    until_within(WAIT_SECS, done).await
}

/// Wait until the async `done` holds, at most `secs` seconds by the clock: a loaded machine makes each pause longer, so the
/// limit is a deadline, not a number of pauses (issue #989). True when it held in time.
pub async fn until_within<F, Fut>(secs: u64, mut done: F) -> bool
where
    F: FnMut() -> Fut,
    Fut: std::future::Future<Output = bool>,
{
    let deadline = std::time::Instant::now() + Duration::from_secs(secs);
    loop {
        if done().await {
            return true;
        }
        if std::time::Instant::now() >= deadline {
            return false;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}
