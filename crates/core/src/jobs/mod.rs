//! Background jobs as the admin and the API show them: a job's state and
//! details, the filters of the Jobs list and the counts of the health panel.
//! (Running jobs is `headla-jobs`; this is only the vocabulary.)

pub mod events;
mod outbox;
pub mod resources;

pub use events::{catalogue as event_catalogue, EventSpec};
pub use outbox::{Attachments, Claim, NewLink, OutboxEvent, OutboxStore, PendingJob, Processed};

use crate::error::{ApiError, ApiResult};
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Every state a job can be in, as the Jobs page names them.
pub const JOB_STATES: [&str; 5] = ["queued", "running", "done", "failed", "cancelled"];

/// Jobs a page of the list holds at most.
pub const MAX_JOB_PAGE: i64 = 200;

/// The name of a project's queue: each Headla schema in one database has its
/// own, so projects never run each other's jobs.
pub fn queue_name(pg_schema: Option<&str>) -> String {
    format!("headla:{}", pg_schema.unwrap_or("public"))
}

/// One job, with what the details panel shows.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct JobInfo {
    pub id: String,
    /// The job's name, such as `webhook.send`.
    pub name: String,
    pub version: u32,
    /// One of [`JOB_STATES`].
    pub state: String,
    /// Runs so far.
    pub attempts: u32,
    /// Runs the job gets in all.
    pub max_attempts: u32,
    /// When it may run (a job queued for later has a time ahead).
    pub run_at: String,
    /// When it last finished a run (None while it never did).
    pub done_at: Option<String>,
    /// Why the last run failed, or why it was cancelled.
    pub error: Option<String>,
    /// The payload the job was queued with.
    pub payload: Value,
}

/// Which jobs the list shows.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct JobFilter {
    pub state: Option<String>,
    pub name: Option<String>,
    pub limit: i64,
    pub offset: i64,
}

impl JobFilter {
    /// A filter whose state (if any) is a real one and whose page is within bounds.
    pub fn checked(mut self) -> ApiResult<JobFilter> {
        if let Some(s) = &self.state {
            if !JOB_STATES.contains(&s.as_str()) {
                return Err(ApiError::invalid_query(format!(
                    "A job state is one of {}.",
                    JOB_STATES.join(", ")
                )));
            }
        }
        self.limit = self.limit.clamp(1, MAX_JOB_PAGE);
        self.offset = self.offset.max(0);
        Ok(self)
    }
}

/// How many jobs are in each state, and how often runs failed lately.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct JobStats {
    pub queued: i64,
    pub running: i64,
    pub failed: i64,
    pub cancelled: i64,
    /// Jobs done in the last 24 hours.
    pub done_24h: i64,
    /// Jobs that ended failed in the last 24 hours.
    pub failed_24h: i64,
}

impl JobStats {
    /// The share of finished jobs of the last 24 hours that failed, in percent;
    /// None when none finished.
    pub fn failure_percent(&self) -> Option<f64> {
        let finished = self.done_24h + self.failed_24h;
        (finished > 0).then(|| (self.failed_24h as f64 * 1000.0 / finished as f64).round() / 10.0)
    }
}

/// What an action on a job (retry, cancel) found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JobAction {
    /// It was done.
    Done,
    /// There is no such job.
    Missing,
    /// The job is in a state the action does not fit; this is its state.
    WrongState(String),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_schema_has_its_own_queue() {
        assert_eq!(queue_name(None), "headla:public");
        assert_eq!(queue_name(Some("headla_check_1")), "headla:headla_check_1");
        assert_ne!(queue_name(Some("a")), queue_name(Some("b")));
    }

    #[test]
    fn a_filter_keeps_real_states_and_pages_in_bounds() {
        let ok = JobFilter {
            state: Some("failed".into()),
            limit: 10_000,
            offset: -5,
            ..Default::default()
        }
        .checked();
        assert_eq!(
            ok.as_ref().map(|f| (f.limit, f.offset)),
            Ok((MAX_JOB_PAGE, 0))
        );
        let bad = JobFilter {
            state: Some("sleeping".into()),
            limit: 10,
            ..Default::default()
        }
        .checked();
        assert!(matches!(bad, Err(ApiError::InvalidQuery(_))));
        let none = JobFilter::default().checked();
        assert_eq!(none.map(|f| f.limit), Ok(1));
    }

    #[test]
    fn the_failure_share_is_of_the_jobs_that_finished() {
        let none = JobStats::default();
        assert_eq!(none.failure_percent(), None);
        let some = JobStats {
            done_24h: 9,
            failed_24h: 1,
            ..Default::default()
        };
        assert_eq!(some.failure_percent(), Some(10.0));
        let third = JobStats {
            done_24h: 2,
            failed_24h: 1,
            ..Default::default()
        };
        assert_eq!(third.failure_percent(), Some(33.3));
    }
}
