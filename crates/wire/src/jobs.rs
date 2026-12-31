//! The shapes of `/jobs`: one job, and the counts of the queue.

use serde::Serialize;
use serde_json::Value;

/// One job as `GET /jobs` and `GET /jobs/{id}` show it.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Job {
    pub id: String,
    /// The job's name, such as `webhook.send`.
    pub name: String,
    pub version: u32,
    /// `queued`, `running`, `done`, `failed` or `cancelled`.
    pub state: String,
    /// Runs so far.
    pub attempts: u32,
    /// Runs the job gets in all.
    pub max_attempts: u32,
    /// When it may run.
    pub run_at: String,
    /// When it last finished a run.
    pub done_at: Option<String>,
    /// Why the last run failed, or why it was cancelled.
    pub error: Option<String>,
    /// The payload the job was queued with.
    pub payload: Value,
}

/// The counts of the queue, as `GET /jobs/stats` shows them.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Stats {
    pub queued: i64,
    pub running: i64,
    pub failed: i64,
    pub cancelled: i64,
    /// Jobs done in the last 24 hours.
    pub done_24h: i64,
    /// Jobs that ended failed in the last 24 hours.
    pub failed_24h: i64,
    /// The share of the jobs finished in the last 24 hours that failed, in percent; null when none finished.
    pub failure_percent: Option<f64>,
}

crate::json_read!(Job {
    id,
    name,
    version,
    state,
    attempts,
    max_attempts,
    run_at,
    done_at: default,
    error: default,
    payload: default
});

crate::json_read!(Stats {
    queued: default,
    running: default,
    failed: default,
    cancelled: default,
    done_24h: default,
    failed_24h: default,
    failure_percent: default
});
#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    /// What the server answered for this job, recorded.
    const JOB: &str = r#"{"id":"j1","name":"webhook.send","version":1,"state":"failed","attempts":3,"max_attempts":5,"run_at":"2026-11-25T10:00:00+00:00","done_at":"2026-11-25T10:05:00+00:00","error":"boom","payload":{"url":"https://example.org"}}"#;
    const STATS: &str = r#"{"queued":2,"running":1,"failed":3,"cancelled":4,"done_24h":7,"failed_24h":1,"failure_percent":12.5}"#;
    const STATS_OF_AN_EMPTY_QUEUE: &str = r#"{"queued":0,"running":0,"failed":0,"cancelled":0,"done_24h":0,"failed_24h":0,"failure_percent":null}"#;

    fn round_trip<T: Serialize + for<'a> Deserialize<'a>>(recorded: &str) -> T {
        let shape: T = serde_json::from_str(recorded).unwrap();
        let again = serde_json::to_string(&shape).unwrap();
        assert_eq!(again, recorded, "the shape writes what the server wrote");
        shape
    }

    #[test]
    fn a_job_is_read_and_written_as_the_server_wrote_it() {
        let job: Job = round_trip(JOB);
        assert_eq!(
            (job.state.as_str(), job.attempts, job.max_attempts),
            ("failed", 3, 5)
        );
        assert_eq!(job.error.as_deref(), Some("boom"));
        assert_eq!(job.payload["url"], "https://example.org");
    }

    #[test]
    fn a_job_without_a_finish_a_fault_or_a_payload_is_read() {
        let bare = r#"{"id":"j2","name":"x","version":1,"state":"queued","attempts":0,"max_attempts":5,"run_at":"t","done_at":null,"error":null,"payload":null}"#;
        let job: Job = round_trip(bare);
        assert!(job.done_at.is_none() && job.error.is_none() && job.payload.is_null());
        let missing: Job = serde_json::from_str(r#"{"id":"j3","name":"x","version":1,"state":"queued","attempts":0,"max_attempts":5,"run_at":"t"}"#).unwrap();
        assert!(missing.done_at.is_none() && missing.payload.is_null());
    }

    #[test]
    fn the_counts_are_read_and_written_as_the_server_wrote_them() {
        let stats: Stats = round_trip(STATS);
        assert_eq!(
            (stats.queued, stats.done_24h, stats.failure_percent),
            (2, 7, Some(12.5))
        );
        let empty: Stats = round_trip(STATS_OF_AN_EMPTY_QUEUE);
        assert_eq!(empty, Stats::default());
    }

    #[test]
    fn counts_that_are_missing_are_zero() {
        let stats: Stats = serde_json::from_str(r#"{"queued":3}"#).unwrap();
        assert_eq!(
            (stats.queued, stats.running, stats.failure_percent),
            (3, 0, None)
        );
    }
}
