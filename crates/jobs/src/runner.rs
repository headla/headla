//! Workers: take jobs from the queue and run them through the registry, with
//! retries and backoff, until told to stop. Stopping is graceful: a worker takes
//! no new job, lets the running ones finish (up to a grace period) and then the
//! queue library hands anything unfinished back to the queue.

use crate::job::{Envelope, JobContext, JobError};
use crate::pause::Pause;
use crate::queue::Queue;
use crate::registry::Registry;
use crate::relay::Relay;
use crate::retry::{Backoff, JobRetry};
use crate::schedule::{self, Schedule};
use crate::subscribe::{self, Rules};
use apalis::prelude::{
    AbortError, Attempt, BoxDynError, Data, TaskId, WorkerBuilder, WorkerBuilderExt, WorkerContext,
};
use apalis_core::backend::ext::BackendExt;
use apalis_postgres::Config;
use futures::FutureExt;
use headla_events::EventBus;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::watch;
use tokio::task::JoinHandle;

/// How many jobs one instance runs at the same time, when nothing else is set.
const JOBS_AT_ONCE: usize = 4;

/// How long the running jobs get to finish when Headla stops.
const STOP_LIMIT: Duration = Duration::from_secs(30);

/// How workers run.
#[derive(Debug, Clone)]
pub struct RunConfig {
    /// How many jobs one instance runs at the same time.
    pub concurrency: usize,
    /// The wait between the runs of a failing job.
    pub backoff: Backoff,
    /// How often the queue is looked at for new jobs.
    pub poll: Duration,
    /// How long running jobs get to finish when stopping.
    pub grace: Duration,
}

impl Default for RunConfig {
    fn default() -> RunConfig {
        RunConfig {
            concurrency: JOBS_AT_ONCE,
            backoff: Backoff::default(),
            poll: Duration::from_secs(1),
            grace: STOP_LIMIT,
        }
    }
}

/// A unique worker name: the queue library refuses two workers with one name.
fn worker_name(queue: &str) -> String {
    format!("{queue}:{}:{}", std::process::id(), uuid_like())
}

/// A short unique suffix without another dependency.
fn uuid_like() -> String {
    use std::sync::atomic::{AtomicU64, Ordering};
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    format!("{nanos:x}-{}", NEXT.fetch_add(1, Ordering::Relaxed))
}

/// Run the handler of `env` so that a panic in it (or in decoding the payload) is an error like
/// any other: a retryable `JobError` that carries the panic's message. This is the last resort
/// handler of the workers (OWASP ASVS 5.0.0 V16.5.4): the worker keeps running, the job goes
/// through the same retries and ends in the failed list with the message, and nothing is lost.
async fn guarded(registry: &Registry, env: Envelope, ctx: JobContext) -> Result<(), JobError> {
    let (name, id) = (env.name.clone(), ctx.id.clone());
    let run = std::panic::AssertUnwindSafe(registry.dispatch(env, ctx));
    match run.catch_unwind().await {
        Ok(done) => done,
        Err(panic) => {
            let message = crate::guard::panic_message(panic.as_ref());
            tracing::error!(job = %name, job_id = %id, %message, "a job handler panicked");
            Err(JobError::retry(format!("{name} panicked: {message}")))
        }
    }
}

/// The one function every job goes through: hand it to its handler, and tell
/// the queue library whether a failure may be retried.
async fn run_job(
    env: Envelope,
    registry: Data<Arc<Registry>>,
    attempt: Attempt,
    id: TaskId,
    worker: WorkerContext,
) -> Result<(), BoxDynError> {
    let max_attempts = registry.max_attempts(&env.name).unwrap_or(1);
    let ctx = JobContext {
        id: id.to_string(),
        attempt: u32::try_from(attempt.current()).unwrap_or(u32::MAX),
        max_attempts,
        worker: worker.name().to_string(),
    };
    let name = env.name.clone();
    match guarded(&registry, env, ctx).await {
        Ok(()) => Ok(()),
        Err(JobError::Fatal(why)) => {
            tracing::warn!(job = %name, %why, "job failed for good");
            Err(Box::new(AbortError::new(why)))
        }
        Err(JobError::Retry(why)) => {
            tracing::warn!(job = %name, %why, "job run failed");
            Err(why.into())
        }
    }
}

/// Workers that are running; `stop` ends them.
#[derive(Debug)]
pub struct Workers {
    queue: Queue,
    name: String,
    stop: watch::Sender<bool>,
    done: JoinHandle<()>,
    ticks: Vec<JoinHandle<()>>,
    grace: Duration,
}

impl Workers {
    /// The name this worker has in the queue (what the jobs it takes are locked by).
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Also turn events from `bus` into jobs, by `rules`, until these workers stop.
    pub fn listen(&mut self, queue: &Queue, bus: &EventBus, rules: Rules) {
        if !rules.is_empty() {
            self.ticks.push(subscribe::run(
                queue.clone(),
                bus,
                rules,
                self.stop.subscribe(),
            ));
        }
    }

    /// Also move the rows of the transactional outbox to the queue every `poll`, until these
    /// workers stop.
    pub fn relay(&mut self, relay: Relay, poll: Duration) {
        self.ticks.push(relay.run(poll, self.stop.subscribe()));
    }

    /// Ask the workers to stop and wait for them: running jobs get the grace
    /// period to finish, then the workers are dropped (the queue library hands
    /// their unfinished jobs back).
    pub async fn stop(self) {
        let _ = self.stop.send(true);
        for t in self.ticks {
            let _ = t.await;
        }
        let mut done = self.done;
        if tokio::time::timeout(self.grace, &mut done).await.is_err() {
            tracing::warn!("workers did not stop in time; abandoning running jobs to the queue");
            done.abort();
        }
        hand_back(&self.queue, &self.name).await;
    }
}

/// Put back the jobs this worker took and did not finish. A worker fetches jobs ahead of running them (`Queued`), and a job whose
/// handler was dropped at the end of the grace period is still `Running`: both rows stay locked by a worker that is gone, and no
/// other worker takes them until the queue library's orphan window (minutes) ends. The ones that finished are `Done` and are left.
///
/// The worker may have dropped a fetch of its own at the moment it closed: the statement is on its way to the database and can
/// commit after this runs. Every connection of the pool that is idle is taken first (taking one waits until the database has
/// answered whatever was left unread on it), so the update comes after that commit.
async fn hand_back(queue: &Queue, worker: &str) {
    let pool = queue.pool();
    let mut held = vec![];
    for _ in 0..pool.size() {
        match tokio::time::timeout(Duration::from_millis(250), pool.acquire()).await {
            Ok(Ok(conn)) => held.push(conn),
            _ => break,
        }
    }
    let update = sqlx::query(
        "UPDATE apalis.jobs SET status = 'Pending', lock_by = NULL, lock_at = NULL
         WHERE job_type = $1 AND lock_by = $2 AND status IN ('Queued', 'Running')",
    )
    .bind(queue.name())
    .bind(worker);
    let handed = match held.last_mut() {
        Some(conn) => update.execute(&mut **conn).await,
        None => update.execute(pool).await,
    };
    match handed {
        Ok(done) if done.rows_affected() > 0 => {
            tracing::info!(
                jobs = done.rows_affected(),
                "jobs this worker had not finished went back to the queue"
            );
        }
        Ok(_) => {}
        Err(e) => {
            tracing::warn!(error = %e, "could not hand back the jobs this worker had not finished")
        }
    }
}

/// Start a worker on `queue` that runs the jobs of `registry`, and tick the
/// `schedules` (each tick queues its job once across all instances).
pub fn start(
    queue: &Queue,
    registry: Arc<Registry>,
    schedules: Vec<Schedule>,
    cfg: &RunConfig,
) -> Workers {
    let (stop, mut stopped) = watch::channel(false);
    let config = Config::default()
        .queue(queue.name())
        .batch_size(cfg.concurrency.max(1));
    let backend = queue
        .storage()
        .with_config(config)
        .poll_with_strategy(Pause::new(cfg.poll));
    let retry = JobRetry::new(registry.clone(), cfg.backoff);
    let name = worker_name(queue.name());
    let worker = WorkerBuilder::new(name.clone())
        .backend(backend)
        .data(registry)
        // The limit wraps the retries: a job in its backoff keeps its slot.
        .concurrency(cfg.concurrency.max(1))
        .retry(retry)
        .build(run_job);
    let done = tokio::spawn(async move {
        let signal = async move {
            let _ = stopped.wait_for(|s| *s).await;
            Ok::<(), apalis_core::error::WorkerError>(())
        };
        if let Err(e) = worker.run_until(signal).await {
            tracing::error!(error = %e, "job worker stopped with an error");
        }
    });
    let ticks = schedules
        .into_iter()
        .map(|s| schedule::run(queue.clone(), s, stop.subscribe()))
        .collect();
    Workers {
        queue: queue.clone(),
        name,
        stop,
        done,
        ticks,
        grace: cfg.grace,
    }
}
