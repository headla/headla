//! The outbox repository (transactional outbox pattern, microservices.io) and the processed
//! messages of idempotent consumers. A commit writes outbox rows through [`insert_job`] and
//! [`insert_event`] in its own transaction (`tx::commit`); the relay moves them to the queue here:
//! the job row in `apalis.jobs` is inserted and the outbox row removed in one transaction, so a row
//! stays until its job exists, and a job's idempotency key (`outbox:` + the row's id) makes a
//! second move harmless (at least once, never twice).

use crate::{db_err, Db, Tx};
use async_trait::async_trait;
use headla_core::{ApiResult, Audit, PendingJob};
use headla_core::{OutboxEvent, OutboxStore};
use serde_json::{json, Value};
use sqlx::FromRow;
use std::time::Duration;

/// Add a job row to the outbox, in the transaction of the change that causes it.
pub(crate) async fn insert_job(tx: &mut Tx, job: &PendingJob) -> ApiResult<()> {
    sqlx::query(
        "INSERT INTO headla_outbox (id, kind, name, version, max_attempts, payload)
         VALUES ($1, 'job', $2, $3, $4, $5)",
    )
    .bind(&job.id)
    .bind(&job.name)
    .bind(job.version as i32)
    .bind(job.max_attempts as i32)
    .bind(&job.payload)
    .execute(&mut **tx)
    .await
    .map(|_| ())
    .map_err(|e| db_err(e, true))
}

/// Add an event row: what the audit entry says happened (`name`), to whom and by whom.
pub(crate) async fn insert_event(tx: &mut Tx, name: &str, audit: &Audit) -> ApiResult<()> {
    let details = json!({
        "collection": audit.collection,
        "item": audit.item,
        "user": audit.user,
        "request": audit.request,
    });
    sqlx::query(
        "INSERT INTO headla_outbox (id, kind, name, payload)
         VALUES ($3, 'event', $1, $2)",
    )
    .bind(name)
    .bind(details)
    .bind(headla_core::items::system_id())
    .execute(&mut **tx)
    .await
    .map(|_| ())
    .map_err(|e| db_err(e, true))
}

/// The characters of a ULID (Crockford's base32).
const ULID_DIGITS: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";

/// A new job id: a time-ordered UUID (version 7) from the one key generator (`items::system_id`), written as a ULID
/// (Crockford's base32, 26 characters; its first 48 bits are the milliseconds, as in a ULID). The queue library reads the id of
/// every job row as a ULID, so a row put in its table by hand needs one.
fn new_job_id() -> String {
    let mut n = uuid::Uuid::parse_str(&headla_core::items::system_id()).map_or(0, |u| u.as_u128());
    let mut out = [b'0'; 26];
    for digit in out.iter_mut().rev() {
        *digit = ULID_DIGITS[(n & 31) as usize];
        n >>= 5;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// Put `job` in the queue `queue` (the library's table), once: a job with this idempotency key
/// that is there already is left as it is.
async fn push(tx: &mut Tx, queue: &str, job: &PendingJob) -> ApiResult<()> {
    let envelope = json!({"name": job.name, "version": job.version, "payload": job.payload});
    let bytes = serde_json::to_vec(&envelope)
        .map_err(|e| headla_core::ApiError::internal(e.to_string()))?;
    sqlx::query(
        "INSERT INTO apalis.jobs (id, job_type, job, status, attempts, max_attempts, run_at, priority, metadata, idempotency_key)
         VALUES ($1, $2, $3, 'Pending', 0, $4, now(), 0, ''::public.hstore, $5)
         ON CONFLICT DO NOTHING",
    )
    .bind(new_job_id())
    .bind(queue)
    .bind(bytes)
    .bind(job.max_attempts as i32)
    .bind(format!("outbox:{}", job.id))
    .execute(&mut **tx)
    .await
    .map(|_| ())
    .map_err(|e| db_err(e, true))
}

/// The outbox of one project: its rows, and the queue they go to.
#[derive(Debug)]
pub struct PgOutbox {
    pub db: Db,
    pub queue: String,
}

#[derive(FromRow)]
struct JobRow {
    id: String,
    name: String,
    version: i32,
    max_attempts: i32,
    payload: Value,
}

#[derive(FromRow)]
struct EventRow {
    id: String,
    name: String,
    payload: Value,
}

impl From<JobRow> for PendingJob {
    fn from(r: JobRow) -> PendingJob {
        PendingJob {
            id: r.id,
            name: r.name,
            version: u32::try_from(r.version).unwrap_or(1),
            payload: r.payload,
            max_attempts: u32::try_from(r.max_attempts).unwrap_or(1).max(1),
        }
    }
}

#[async_trait]
impl OutboxStore for PgOutbox {
    async fn add(&self, jobs: Vec<PendingJob>) -> ApiResult<()> {
        let mut tx = self.db.begin().await?;
        for job in &jobs {
            insert_job(&mut tx, job).await?;
        }
        tx.commit().await.map_err(|e| db_err(e, true))
    }

    async fn forward(&self, batch: usize) -> ApiResult<usize> {
        let mut tx = self.db.begin().await?;
        let rows: Vec<JobRow> = sqlx::query_as(
            "SELECT id, name, version, max_attempts, payload FROM headla_outbox
             WHERE kind = 'job' AND due <= now() ORDER BY created, id LIMIT $1
             FOR UPDATE SKIP LOCKED",
        )
        .bind(batch as i64)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| db_err(e, true))?;
        let ids: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();
        let moved = rows.len();
        for row in rows {
            push(&mut tx, &self.queue, &row.into()).await?;
        }
        sqlx::query("DELETE FROM headla_outbox WHERE id = ANY($1)")
            .bind(&ids)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err(e, true))?;
        tx.commit().await.map_err(|e| db_err(e, true))?;
        Ok(moved)
    }

    async fn claim_events(&self, batch: usize, lease: Duration) -> ApiResult<Vec<OutboxEvent>> {
        let rows: Vec<EventRow> = sqlx::query_as(
            "UPDATE headla_outbox SET due = now() + make_interval(secs => $2), attempts = attempts + 1
             WHERE id IN (SELECT id FROM headla_outbox WHERE kind = 'event' AND due <= now()
                          ORDER BY created, id LIMIT $1 FOR UPDATE SKIP LOCKED)
             RETURNING id, name, payload",
        )
        .bind(batch as i64)
        .bind(lease.as_secs_f64())
        .fetch_all(&self.db.pool)
        .await
        .map_err(|e| db_err(e, true))?;
        Ok(rows
            .into_iter()
            .map(|r| OutboxEvent {
                id: r.id,
                name: r.name,
                payload: r.payload,
            })
            .collect())
    }

    async fn finish_event(&self, id: &str, jobs: Vec<PendingJob>) -> ApiResult<()> {
        let mut tx = self.db.begin().await?;
        for job in &jobs {
            push(&mut tx, &self.queue, job).await?;
        }
        sqlx::query("DELETE FROM headla_outbox WHERE id = $1")
            .bind(id)
            .execute(&mut *tx)
            .await
            .map_err(|e| db_err(e, true))?;
        tx.commit().await.map_err(|e| db_err(e, true))
    }

    async fn pending(&self) -> ApiResult<u64> {
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM headla_outbox")
            .fetch_one(&self.db.pool)
            .await
            .map_err(|e| db_err(e, true))?;
        Ok(u64::try_from(n).unwrap_or(0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_job_id_is_a_ulid_that_sorts_by_time() {
        let (a, b) = (new_job_id(), new_job_id());
        for id in [&a, &b] {
            assert_eq!(id.len(), 26);
            assert!(id.bytes().all(|c| ULID_DIGITS.contains(&c)), "{id}");
            assert!(
                id.as_bytes()[0] <= b'7',
                "48 bits of time fit in 10 characters: {id}"
            );
        }
        assert_ne!(a, b);
        assert!(a < b, "ids made one after the other grow: {a} {b}");
        // The ULID is the text of a time-ordered UUID (version 7) from the one key generator (issue #286).
        let bits = a.bytes().fold(0u128, |n, c| {
            let digit = ULID_DIGITS.iter().position(|d| *d == c).unwrap_or(0);
            (n << 5) | digit as u128
        });
        assert_eq!(uuid::Uuid::from_u128(bits).get_version_num(), 7, "{a}");
    }
}
