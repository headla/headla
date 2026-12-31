//! The queue: put jobs in. Storage is the queue library's PostgreSQL backend, so
//! a job is a row that any instance's worker can take.

use crate::job::{Envelope, Job, JobError};
use apalis::prelude::{TaskBuilder, TaskSink};
use apalis_postgres::{Config, PgPool, PostgresStorage};
use std::time::Duration;

/// A job could not be queued.
#[derive(Debug, thiserror::Error)]
pub enum QueueError {
    #[error(transparent)]
    Job(#[from] JobError),
    #[error("the job queue is not reachable: {0}")]
    Storage(String),
}

/// What happened to a job that was queued with an idempotency key.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Queued {
    /// A new job was stored.
    New,
    /// A job with this key was queued before (by this or another instance); nothing was added.
    Duplicate,
}

/// Where jobs are queued, and (with a worker) taken from.
#[derive(Clone, Debug)]
pub struct Queue {
    pool: PgPool,
    name: String,
}

/// Is this the error of a second job with the same idempotency key?
fn is_duplicate(e: &apalis_postgres::Error) -> bool {
    match e {
        apalis_postgres::Error::Database(sqlx::Error::Database(d)) => d.is_unique_violation(),
        _ => false,
    }
}

impl Queue {
    pub fn new(pool: PgPool, name: impl Into<String>) -> Queue {
        Queue {
            pool,
            name: name.into(),
        }
    }

    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn pool(&self) -> &PgPool {
        &self.pool
    }

    /// The storage of this queue (one per use; it is cheap).
    pub(crate) fn storage(&self) -> PostgresStorage<Envelope> {
        PostgresStorage::new(&self.pool).with_config(Config::default().queue(&self.name))
    }

    /// Queue `job` to run as soon as a worker is free.
    pub async fn enqueue<J: Job>(&self, job: &J) -> Result<(), QueueError> {
        self.push(job, Duration::ZERO, None).await.map(|_| ())
    }

    /// Queue `job` to run after `delay`.
    pub async fn enqueue_in<J: Job>(&self, job: &J, delay: Duration) -> Result<(), QueueError> {
        self.push(job, delay, None).await.map(|_| ())
    }

    /// Queue `job` once per `key`: a second call with the same key (from any
    /// instance) adds nothing. This is how a repeating job runs on one instance only.
    pub async fn enqueue_once<J: Job>(
        &self,
        job: &J,
        key: &str,
        delay: Duration,
    ) -> Result<Queued, QueueError> {
        self.push(job, delay, Some(key)).await
    }

    async fn push<J: Job>(
        &self,
        job: &J,
        delay: Duration,
        key: Option<&str>,
    ) -> Result<Queued, QueueError> {
        let mut task = TaskBuilder::new(Envelope::of(job)?)
            .max_attempts(J::MAX_ATTEMPTS.max(1) as usize)
            .run_after(delay);
        if let Some(key) = key {
            task = task.idempotency_key(key);
        }
        match self.storage().push_task(task.build()).await {
            Ok(()) => Ok(Queued::New),
            Err(apalis::prelude::TaskSinkError::PushError(e)) if is_duplicate(&e) => {
                Ok(Queued::Duplicate)
            }
            Err(e) => Err(QueueError::Storage(e.to_string())),
        }
    }
}
