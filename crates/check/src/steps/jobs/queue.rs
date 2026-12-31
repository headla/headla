//! Issue #33: the background job queue, with two instances running: a job that
//! fails twice and then succeeds, a job that ends in the failed list (and waits
//! there for the browser step to retry it from the admin), a job queued for later
//! (for the browser step to cancel) and a repeating job that runs once per tick.

use crate::report::Report;
use super::listed::jobs_of;
use crate::target::Target;
use headla::jobs::{registry, run_with, schedules};
use headla::libs::jobs::{Backoff, Job, JobError, Queue, Registry, RunConfig, Schedule, Workers};
use headla::Started;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// The steps this file defines: each is registered where it is written.
pub const STEPS: &[crate::steps::StepInfo] = &[crate::steps::StepInfo::local("queue", 500)];

/// Fails twice, then succeeds (four runs allowed).
#[derive(Serialize, Deserialize)]
pub struct Flaky;
impl Job for Flaky {
    const NAME: &'static str = "selftest.flaky";
    const MAX_ATTEMPTS: u32 = 4;
}

/// Fails both of its runs, so it ends in the failed list; a retry from the admin finds it healthy.
#[derive(Serialize, Deserialize)]
pub struct Stubborn;
impl Job for Stubborn {
    const NAME: &'static str = "selftest.stubborn";
    const MAX_ATTEMPTS: u32 = 2;
}

/// Queued for later, to be cancelled from the admin.
#[derive(Serialize, Deserialize)]
pub struct Later;
impl Job for Later {
    const NAME: &'static str = "selftest.later";
}

/// Repeats every second.
#[derive(Serialize, Deserialize)]
pub struct Beat;
impl Job for Beat {
    const NAME: &'static str = "selftest.beat";
}

/// How many times each handler ran, over both instances.
#[derive(Default)]
pub struct Runs {
    flaky: AtomicU32,
    stubborn: AtomicU32,
    beat: AtomicU32,
}

/// The built-in handlers and those of the self-test, counting into `runs`.
fn handlers(started: &Started, runs: Arc<Runs>) -> Registry {
    let (flaky, stubborn, beat) = (runs.clone(), runs.clone(), runs);
    registry(started)
        .on::<Flaky, _, _>(move |_, _| {
            let n = flaky.flaky.fetch_add(1, Ordering::SeqCst) + 1;
            async move {
                if n <= 2 {
                    Err(JobError::retry(format!("flaky run {n} failed on purpose")))
                } else {
                    Ok(())
                }
            }
        })
        .on::<Stubborn, _, _>(move |_, _| {
            let n = stubborn.stubborn.fetch_add(1, Ordering::SeqCst) + 1;
            async move {
                if n <= 2 {
                    Err(JobError::retry(format!(
                        "stubborn run {n} failed on purpose"
                    )))
                } else {
                    Ok(())
                }
            }
        })
        .on::<Later, _, _>(|_, _| async { Ok(()) })
        .on::<Beat, _, _>(move |_, _| {
            beat.beat.fetch_add(1, Ordering::SeqCst);
            async { Ok(()) }
        })
}

/// Short waits, so the step takes seconds.
fn quick() -> RunConfig {
    RunConfig {
        concurrency: 2,
        backoff: Backoff {
            base: Duration::from_millis(100),
            max: Duration::from_millis(400),
        },
        poll: Duration::from_millis(200),
        grace: Duration::from_secs(10),
    }
}

/// Two instances (each with its own workers and tickers) and the jobs they start with.
pub struct Rig {
    instances: Vec<Workers>,
    runs: Arc<Runs>,
}

/// Start two instances, queue the jobs and let the repeating one tick.
pub async fn start(started: &Started) -> Result<Rig, String> {
    let queue: Queue = headla::jobs::queue(started);
    let runs = Arc::new(Runs::default());
    let mut instances = vec![];
    for _ in 0..2 {
        let mut every = schedules();
        every.extend(Schedule::new("selftest.beat", "* * * * * *", || Beat));
        instances.push(run_with(
            started,
            handlers(started, runs.clone()),
            every,
            &quick(),
        ));
    }
    let queuing = async {
        queue.enqueue(&Flaky).await?;
        queue.enqueue(&Stubborn).await?;
        queue.enqueue_in(&Later, Duration::from_secs(3600)).await
    };
    queuing.await.map_err(|e| e.to_string())?;
    Ok(Rig { instances, runs })
}

/// The longest any wait of this step lasts (issue #1329). A wait ends the moment its condition holds, so the limit only has to outlast
/// a server that runs several self-tests.
const LIMIT: Duration = Duration::from_secs(60);

/// Wait until `ok` holds for the jobs of `name`, at most [`LIMIT`]; the jobs as they are
/// when the wait ends (also when it times out, so the caller can say what it saw). An error answer of
/// the job list ends the wait with that error at once (issue #434).
async fn wait_for(
    t: &Target,
    admin: &str,
    name: &str,
    ok: fn(&[Value]) -> bool,
) -> Result<Vec<Value>, String> {
    let what = format!("the jobs named {name}");
    let seen = crate::wait::until(&what, LIMIT, || async {
        match jobs_of(t, admin, name).await {
            Ok(jobs) => ok(&jobs).then_some(Ok(jobs)),
            Err(e) => Some(Err(e)),
        }
    })
    .await;
    match seen {
        Ok(found) => found,
        Err(_) => jobs_of(t, admin, name).await,
    }
}

fn state_of(jobs: &[Value]) -> (String, i64) {
    let j = jobs.first().cloned().unwrap_or_default();
    (
        j["state"].as_str().unwrap_or("none").to_string(),
        j["attempts"].as_i64().unwrap_or(-1),
    )
}

/// Fails twice, succeeds on the third run.
async fn flaky(t: &Target, admin: &str) -> Result<String, String> {
    let jobs = wait_for(t, admin, "selftest.flaky", |j| state_of(j).0 == "done").await?;
    match state_of(&jobs) {
        (s, 3) if s == "done" => {
            Ok("a job that failed twice (with backoff) succeeded on its third run".into())
        }
        other => Err(format!("the flaky job ended as {other:?}")),
    }
}

/// Ends failed after both runs, with the reason, and is not run again by itself.
async fn stubborn(t: &Target, admin: &str, runs: &Runs) -> Result<String, String> {
    let jobs = wait_for(t, admin, "selftest.stubborn", |j| {
        state_of(j).0 == "failed"
    })
    .await?;
    // "Not run again by itself" has no event to wait for: the repeating job runs on the same
    // workers, so once it has run again after the failure, the workers have looked at the queue
    // since and left the failed job alone.
    let beats = runs.beat.load(Ordering::SeqCst);
    crate::wait::until(
        "the workers to look at the queue again",
        LIMIT,
        || async { (runs.beat.load(Ordering::SeqCst) > beats).then_some(()) },
    )
    .await?;
    let n = runs.stubborn.load(Ordering::SeqCst);
    let error = jobs
        .first()
        .map(|j| j["error"].to_string())
        .unwrap_or_default();
    if state_of(&jobs) != ("failed".to_string(), 2) || n != 2 || !error.contains("stubborn run 2") {
        return Err(format!(
            "the stubborn job: {:?}, {n} runs, error {error}",
            state_of(&jobs)
        ));
    }
    Ok("a job that kept failing ended in the failed list with its error after 2 runs and was not dropped".into())
}

/// The idempotency key of every tick of the repeating job that was queued.
async fn beat_keys(started: &Started) -> Result<Vec<(String,)>, String> {
    sqlx::query_as(
        "SELECT idempotency_key FROM apalis.jobs WHERE job_type = $1 AND idempotency_key LIKE 'selftest.beat@%'",
    )
    .bind(headla::jobs::queue(started).name())
    .fetch_all(&started.db.pool)
    .await
    .map_err(|e| e.to_string())
}

/// The repeating job ran once per tick although two instances ticked.
async fn repeating(started: &Started, runs: &Runs) -> Result<String, String> {
    // Wait until the schedule has ticked three times and the runs have caught up with the ticks
    // (all but the newest one, which may still wait for a worker).
    // The runs are read first: a tick is queued before it runs, so the ticks never trail them.
    let (keys, ran) = crate::wait::until("three ticks, run", LIMIT, || async {
        let ran = runs.beat.load(Ordering::SeqCst);
        let keys = beat_keys(started).await.ok()?;
        (keys.len() >= 3 && ran as usize + 1 >= keys.len()).then_some((keys, ran))
    })
    .await?;
    let ticks = keys.len() as u32;
    let mut unique: Vec<&String> = keys.iter().map(|k| &k.0).collect();
    unique.sort();
    unique.dedup();
    if ticks < 3 || unique.len() as u32 != ticks || ran > ticks || ran + 2 < ticks {
        return Err(format!(
            "{ticks} ticks ({} distinct), {ran} runs",
            unique.len()
        ));
    }
    Ok(format!(
        "a repeating job ticked {ticks} times on two instances and ran {ran} times, once per tick"
    ))
}

impl Rig {
    /// Check the three behaviours (the failed and the delayed job stay for the
    /// browser step). The instances keep running until `stop`.
    pub async fn check(&self, started: &Started, t: &Target, r: &mut Report) {
        let Some(admin) = t.login("admin@example.com", crate::password::demo()).await else {
            r.record("queue", false, "could not sign in through the API");
            return;
        };
        let checked = async {
            let a = flaky(t, &admin).await?;
            let b = stubborn(t, &admin, &self.runs).await?;
            let c = repeating(started, &self.runs).await?;
            Ok::<String, String>(format!("{a}; {b}; {c}"))
        }
        .await;
        match checked {
            Ok(d) => r.record("queue", true, d),
            Err(e) => r.record("queue", false, e),
        }
    }

    /// Stop both instances: running jobs finish first.
    pub async fn stop(self) {
        for workers in self.instances {
            workers.stop().await;
        }
    }
}
