//! Headla's background jobs on the `apalis` queue library with PostgreSQL.
//!
//! A job is a typed struct with a name and a version ([`Job`]), stored as JSON.
//! Workers take jobs from the shared table, so work runs on any instance; a failed
//! run is retried with exponential backoff up to the job's maximum, and a job
//! that keeps failing stays in the failed list instead of being dropped.

mod guard;
mod hand_back;
mod job;
mod pause;
mod processed;
mod queue;
mod registry;
mod relay;
mod retry;
mod runner;
mod schedule;
mod subscribe;

pub use guard::panic_message;
pub use job::{Envelope, Job, JobContext, JobError};
pub use processed::MemoryProcessed;
pub use queue::{Queue, QueueError, Queued};
pub use registry::Registry;
pub use relay::Relay;
pub use retry::{should_retry, Backoff, JobRetry};
pub use runner::{start, RunConfig, Workers};
pub use schedule::{parse_cron, Schedule, ScheduleError};
pub use subscribe::Rules;
