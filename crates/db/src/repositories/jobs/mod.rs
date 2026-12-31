//! The job repository: what the Jobs page reads and the two actions on a job.
//! The queue itself (queuing, taking, running) is the queue library's; its table
//! `apalis.jobs` is described in `migrations/0001_initial.sql`. Everything here is
//! limited to this project's queue, and a job's state is worked out in SQL from
//! the library's status.

pub(crate) mod outbox;
mod processed;

pub use outbox::PgOutbox;
pub use processed::PgProcessed;

use crate::{commit, db_err, Db};
use async_trait::async_trait;
use headla_core::*;
use serde_json::Value;
use sqlx::{AssertSqlSafe, FromRow, Postgres};

/// The state of a job as the Jobs page names it, from the library's status.
/// A failed job with runs left is about to run again, so it counts as queued;
/// a job that was killed is cancelled when the cancel left its mark, else failed.
const STATE: &str = "CASE
    WHEN status IN ('Pending', 'Queued') OR (status = 'Failed' AND attempts < max_attempts) THEN 'queued'
    WHEN status = 'Running' THEN 'running'
    WHEN status = 'Done' THEN 'done'
    WHEN status = 'Killed' AND last_result ->> 'Err' LIKE 'Cancelled%' THEN 'cancelled'
    ELSE 'failed' END";

/// A job's columns, with the envelope opened up.
const COLUMNS: &str = "id, max_attempts, attempts,
    to_char(run_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS run_at,
    to_char(done_at AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS done_at,
    last_result ->> 'Err' AS error,
    convert_from(job, 'UTF8')::jsonb AS envelope";

#[async_trait]
pub trait JobRepository: Send + Sync {
    /// One page of jobs (newest first) and how many jobs match in all.
    async fn list(&self, filter: &JobFilter) -> ApiResult<(Vec<JobInfo>, i64)>;
    async fn get(&self, id: &str) -> ApiResult<Option<JobInfo>>;
    /// The counts of the health panel.
    async fn stats(&self) -> ApiResult<JobStats>;
    /// Queue a failed or cancelled job again, with all its runs back.
    async fn retry(&self, id: &str, audit: Audit) -> ApiResult<JobAction>;
    /// Cancel a job that has not started.
    async fn cancel(&self, id: &str, audit: Audit) -> ApiResult<JobAction>;
    /// Forget jobs that finished well more than `days` days ago; returns how many.
    async fn clean_up(&self, days: u32) -> ApiResult<u64>;
}

#[derive(Debug)]
pub struct PgJobRepository {
    pub db: Db,
    pub queue: String,
}

#[derive(FromRow)]
struct Row {
    id: String,
    state: String,
    attempts: i32,
    max_attempts: i32,
    run_at: String,
    done_at: Option<String>,
    error: Option<String>,
    envelope: Value,
}

impl From<Row> for JobInfo {
    fn from(r: Row) -> JobInfo {
        let text = |k: &str| r.envelope[k].as_str().unwrap_or("").to_string();
        JobInfo {
            name: text("name"),
            version: r.envelope["version"].as_u64().unwrap_or(1) as u32,
            payload: r.envelope["payload"].clone(),
            id: r.id,
            state: r.state,
            attempts: r.attempts.max(0) as u32,
            max_attempts: r.max_attempts.max(0) as u32,
            run_at: r.run_at,
            done_at: r.done_at,
            error: r.error,
        }
    }
}

/// The audit entry of an action on a job.
fn note(audit: &mut Audit, before: &str, after: &str) {
    audit.before = Some(serde_json::json!({"state": before}));
    audit.after = Some(serde_json::json!({"state": after}));
}

impl PgJobRepository {
    async fn state_of(&self, id: &str) -> ApiResult<Option<String>> {
        let sql = format!("SELECT {STATE} FROM apalis.jobs WHERE id = $1 AND job_type = $2");
        sqlx::query_scalar::<Postgres, String>(AssertSqlSafe(sql))
            .bind(id)
            .bind(&self.queue)
            .fetch_optional(&self.db.pool)
            .await
            .map_err(|e| db_err(e, false))
    }

    /// Run an update that changes one job; None = no row matched.
    async fn change(&self, sql: &'static str, id: &str, audit: &Audit) -> ApiResult<bool> {
        let mut tx = self.db.begin().await?;
        let changed = sqlx::query(sql)
            .bind(id)
            .bind(&self.queue)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err(e, true))?
            .rows_affected()
            > 0;
        if changed {
            commit(tx, audit).await?;
        }
        Ok(changed)
    }

    /// What an action that changed nothing found: no such job, or a job in the wrong state.
    async fn refused(&self, id: &str) -> ApiResult<JobAction> {
        Ok(match self.state_of(id).await? {
            Some(state) => JobAction::WrongState(state),
            None => JobAction::Missing,
        })
    }
}

#[async_trait]
impl JobRepository for PgJobRepository {
    async fn list(&self, filter: &JobFilter) -> ApiResult<(Vec<JobInfo>, i64)> {
        let inner = format!(
            "SELECT {COLUMNS}, {STATE} AS state, convert_from(job, 'UTF8')::jsonb ->> 'name' AS name
             FROM apalis.jobs WHERE job_type = $1"
        );
        let wanted = "($2::text IS NULL OR state = $2) AND ($3::text IS NULL OR name = $3)";
        let page =
            format!("SELECT * FROM ({inner}) j WHERE {wanted} ORDER BY id DESC LIMIT $4 OFFSET $5");
        let mut tx = self.db.begin().await?;
        let rows = sqlx::query_as::<Postgres, Row>(AssertSqlSafe(page))
            .bind(&self.queue)
            .bind(&filter.state)
            .bind(&filter.name)
            .bind(filter.limit)
            .bind(filter.offset)
            .fetch_all(&mut *tx)
            .await
            .map_err(|e| db_err(e, false))?;
        let count = format!("SELECT count(*) FROM ({inner}) j WHERE {wanted}");
        let total = sqlx::query_scalar::<Postgres, i64>(AssertSqlSafe(count))
            .bind(&self.queue)
            .bind(&filter.state)
            .bind(&filter.name)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| db_err(e, false))?;
        let _ = tx.rollback().await;
        Ok((rows.into_iter().map(JobInfo::from).collect(), total))
    }

    async fn get(&self, id: &str) -> ApiResult<Option<JobInfo>> {
        let sql = format!(
            "SELECT {COLUMNS}, {STATE} AS state FROM apalis.jobs WHERE id = $1 AND job_type = $2"
        );
        let row = sqlx::query_as::<Postgres, Row>(AssertSqlSafe(sql))
            .bind(id)
            .bind(&self.queue)
            .fetch_optional(&self.db.pool)
            .await
            .map_err(|e| db_err(e, false))?;
        Ok(row.map(JobInfo::from))
    }

    async fn stats(&self) -> ApiResult<JobStats> {
        let sql = format!(
            "SELECT
               count(*) FILTER (WHERE s = 'queued'),
               count(*) FILTER (WHERE s = 'running'),
               count(*) FILTER (WHERE s = 'failed'),
               count(*) FILTER (WHERE s = 'cancelled'),
               count(*) FILTER (WHERE s = 'done' AND done_at > now() - interval '24 hours'),
               count(*) FILTER (WHERE s = 'failed' AND done_at > now() - interval '24 hours')
             FROM (SELECT {STATE} AS s, done_at FROM apalis.jobs WHERE job_type = $1) j"
        );
        let c: (i64, i64, i64, i64, i64, i64) = sqlx::query_as(AssertSqlSafe(sql))
            .bind(&self.queue)
            .fetch_one(&self.db.pool)
            .await
            .map_err(|e| db_err(e, false))?;
        Ok(JobStats {
            queued: c.0,
            running: c.1,
            failed: c.2,
            cancelled: c.3,
            done_24h: c.4,
            failed_24h: c.5,
        })
    }

    async fn retry(&self, id: &str, mut audit: Audit) -> ApiResult<JobAction> {
        note(&mut audit, "failed", "queued");
        let sql = "UPDATE apalis.jobs
             SET status = 'Pending', attempts = 0, run_at = now(),
                 lock_by = NULL, lock_at = NULL, done_at = NULL
             WHERE id = $1 AND job_type = $2
               AND (status = 'Killed' OR (status = 'Failed' AND attempts >= max_attempts))";
        if self.change(sql, id, &audit).await? {
            return Ok(JobAction::Done);
        }
        self.refused(id).await
    }

    async fn cancel(&self, id: &str, mut audit: Audit) -> ApiResult<JobAction> {
        note(&mut audit, "queued", "cancelled");
        let sql = "UPDATE apalis.jobs
             SET status = 'Killed', done_at = now(),
                 last_result = '{\"Err\": \"Cancelled by an administrator\"}'::jsonb
             WHERE id = $1 AND job_type = $2 AND status = 'Pending'";
        if self.change(sql, id, &audit).await? {
            return Ok(JobAction::Done);
        }
        self.refused(id).await
    }

    async fn clean_up(&self, days: u32) -> ApiResult<u64> {
        let days = i32::try_from(days).unwrap_or(i32::MAX);
        let pool = &self.db.pool;
        let fail = |e| db_err(e, true);
        let jobs = sqlx::query(
            "DELETE FROM apalis.jobs
             WHERE job_type = $1 AND status = 'Done' AND done_at < now() - make_interval(days => $2)",
        )
        .bind(&self.queue)
        .bind(days)
        .execute(pool)
        .await
        .map_err(fail)?
        .rows_affected();
        // What only has a use while it is fresh: the ids of sent messages (a job that runs again
        // does so within minutes), links that expired or were used, and sessions that ended by
        // timeout (a session that was signed out is deleted at once).
        let sent = sqlx::query(
            "DELETE FROM headla_processed_messages WHERE processed < now() - make_interval(days => $1)",
        )
        .bind(days)
        .execute(pool)
        .await
        .map_err(fail)?
        .rows_affected();
        let links = sqlx::query(
            "DELETE FROM headla_one_time_tokens
             WHERE expires < now() - interval '1 day' OR used < now() - interval '1 day'",
        )
        .execute(pool)
        .await
        .map_err(fail)?
        .rows_affected();
        let sessions = sqlx::query(
            "DELETE FROM headla_sessions
             WHERE absolute_until < now() - interval '1 day' OR expires < now() - interval '1 day'",
        )
        .execute(pool)
        .await
        .map_err(fail)?
        .rows_affected();
        Ok(jobs + sent + links + sessions + forget_spent(pool).await?)
    }
}

/// Remove the digests of spent refresh tokens (issue #853) a day after the longest idle timeout: no session setting still asks
/// about them.
async fn forget_spent(pool: &sqlx::PgPool) -> ApiResult<u64> {
    let hours = i32::try_from(*IDLE_HOURS.end())
        .unwrap_or(i32::MAX)
        .saturating_add(24);
    let sql = "DELETE FROM headla_spent_tokens WHERE spent_at < now() - make_interval(hours => $1)";
    let gone = sqlx::query(sql)
        .bind(hours)
        .execute(pool)
        .await
        .map_err(|e| db_err(e, true))?;
    Ok(gone.rows_affected())
}
