//! The outbox (transactional outbox pattern, microservices.io): what a service asks the repository to store in
//! the same transaction as a change (a job or an event that the change causes, written by the same commit, so
//! the change and its follow-up work exist together or not at all), and the ports the relay uses to move the rows
//! to the job queue (at least once; a row goes away only once its job is in the queue, and the job's idempotency
//! key, `outbox:` + the row's id, makes a second move harmless). The PostgreSQL implementation is in
//! `headla-db`; these are the ports, in the core so that the database crate does not depend on the job runner.

use crate::error::ApiResult;
use async_trait::async_trait;
use serde_json::Value;
use std::time::Duration;

/// An event row: what happened (`item.created`, ...) and its details (collection, item, user,
/// request). The relay turns it into the jobs the rules of that event ask for.
#[derive(Debug, Clone, PartialEq)]
pub struct OutboxEvent {
    pub id: String,
    pub name: String,
    pub payload: Value,
}

#[async_trait]
pub trait OutboxStore: Send + Sync {
    /// Store jobs in the outbox in a transaction of their own (no other change goes with them).
    async fn add(&self, jobs: Vec<PendingJob>) -> ApiResult<()>;
    /// Move up to `batch` due job rows to the queue, in one transaction: either the jobs are
    /// queued and the rows are gone, or nothing changed. Returns how many moved.
    async fn forward(&self, batch: usize) -> ApiResult<usize>;
    /// Lease up to `batch` due event rows: they are not handed out again before `lease` passes.
    async fn claim_events(&self, batch: usize, lease: Duration) -> ApiResult<Vec<OutboxEvent>>;
    /// Queue `jobs` for the event `id` and finish its row, in one transaction.
    async fn finish_event(&self, id: &str, jobs: Vec<PendingJob>) -> ApiResult<()>;
    /// How many rows wait to be moved.
    async fn pending(&self) -> ApiResult<u64>;
}

/// What [`Processed::begin`] found out about a message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    /// Nobody has handled it: this run marked it as being handled and goes on.
    Fresh,
    /// It was handled to the end: skip it.
    Done,
    /// Another run marked it a moment ago and has not finished: wait and look again.
    InFlight,
    /// A run marked it long ago and never finished (its worker stopped): the effect may or may not
    /// have happened. This run took the marker over and goes on, so the effect may be repeated.
    MaybeDone,
}

#[async_trait]
pub trait Processed: Send + Sync {
    /// Was message `id` already handled to the end by `consumer`?
    async fn seen(&self, consumer: &str, id: &str) -> Result<bool, String>;
    /// Mark message `id` as being handled by this run, before its effect: see [`Claim`]. A marker
    /// that is older than `stale_after` is taken over (the run that made it is gone).
    async fn begin(&self, consumer: &str, id: &str, stale_after: Duration)
        -> Result<Claim, String>;
    /// Remember that `consumer` handled message `id` to the end.
    async fn record(&self, consumer: &str, id: &str) -> Result<(), String>;
    /// The effect did not happen (the run failed before it): take the marker away, so the retry
    /// does not wait for it.
    async fn release(&self, consumer: &str, id: &str) -> Result<(), String>;
}

/// A job to queue: the name and version of its handler, its payload and how many runs it gets.
/// `id` is stable: it names the outbox row, gives the queued job its idempotency key (`outbox:` +
/// id) and (for a message) is the message's own id, so a row that is relayed twice queues one job.
#[derive(Clone, Debug, PartialEq)]
pub struct PendingJob {
    pub id: String,
    pub name: String,
    pub version: u32,
    pub payload: Value,
    pub max_attempts: u32,
}

/// A one-time link to store with the change that makes it meaningful (an invited person and the
/// link in their invite), so a link is never stored for a change that was rolled back.
#[derive(Clone, PartialEq, Eq)]
pub struct NewLink {
    pub token_hash: String,
    pub user_id: String,
    /// `invite`, `reset` or `email_change`.
    pub purpose: String,
    pub ttl_secs: u64,
    /// What the link applies (the new address of an email change; empty otherwise).
    pub payload: String,
}

impl std::fmt::Debug for NewLink {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewLink")
            .field("token_hash", &"[redacted]")
            .field("user_id", &self.user_id)
            .field("purpose", &self.purpose)
            .field("ttl_secs", &self.ttl_secs)
            .field("payload", &self.payload)
            .finish()
    }
}

/// The work a commit carries along.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Attachments {
    /// Jobs to queue once the change is committed.
    pub jobs: Vec<PendingJob>,
    /// Links to store with the change.
    pub links: Vec<NewLink>,
    /// The event the change is (`item.created`, ...), kept for the relay to turn into the jobs
    /// its rules ask for; the audit entry names the collection, the item and the person.
    pub event: Option<String>,
    /// The version of the item's draft that the change makes live: the draft goes with the change, and when it has another version by then, or
    /// is gone, nothing is written.
    pub draft: Option<i64>,
    /// The scheduled change that this change is: it is done with the commit, and when it does not wait any more, nothing is written.
    pub schedule: Option<i64>,
}

impl Attachments {
    pub fn is_empty(&self) -> bool {
        self.jobs.is_empty()
            && self.links.is_empty()
            && self.event.is_none()
            && self.draft.is_none()
            && self.schedule.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn nothing_is_attached_until_one_of_the_kinds_is() {
        assert!(Attachments::default().is_empty());
        let event = Attachments {
            event: Some("item.updated".into()),
            ..Attachments::default()
        };
        let draft = Attachments {
            draft: Some(7),
            ..Attachments::default()
        };
        let schedule = Attachments {
            schedule: Some(7),
            ..Attachments::default()
        };
        assert!(!event.is_empty() && !draft.is_empty() && !schedule.is_empty());
    }
}
