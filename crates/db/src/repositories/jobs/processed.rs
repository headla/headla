//! The messages handled by idempotent consumers (microservices.io, "Pattern: Idempotent Consumer"),
//! in `headla_processed_messages`: a row is marked `sending` before the effect and `done` after it,
//! so a worker that stops in between leaves a mark that the next run can tell from a finished
//! message (`docs/email.md`, "A worker that stops after the send").

use crate::Db;
use async_trait::async_trait;
use headla_core::{Claim, Processed};
use std::time::Duration;

/// The messages handled by idempotent consumers (`headla_processed_messages`).
#[derive(Debug)]
pub struct PgProcessed {
    pub db: Db,
}

#[async_trait]
impl Processed for PgProcessed {
    async fn seen(&self, consumer: &str, id: &str) -> Result<bool, String> {
        sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM headla_processed_messages
              WHERE consumer = $1 AND message_id = $2 AND state = 'done')",
        )
        .bind(consumer)
        .bind(id)
        .fetch_one(&self.db.pool)
        .await
        .map_err(|e| e.to_string())
    }

    /// One statement decides: a new row is a fresh claim; an old unfinished marker is taken over
    /// (its `processed` time moves to now, so two runs cannot both take it); the rest is read.
    async fn begin(
        &self,
        consumer: &str,
        id: &str,
        stale_after: Duration,
    ) -> Result<Claim, String> {
        let pool = &self.db.pool;
        let e = |e: sqlx::Error| e.to_string();
        let fresh = sqlx::query(
            "INSERT INTO headla_processed_messages (consumer, message_id, state) VALUES ($1, $2, 'sending')
             ON CONFLICT DO NOTHING",
        )
        .bind(consumer)
        .bind(id)
        .execute(pool)
        .await
        .map_err(e)?;
        if fresh.rows_affected() > 0 {
            return Ok(Claim::Fresh);
        }
        let taken = sqlx::query(
            "UPDATE headla_processed_messages SET processed = now()
              WHERE consumer = $1 AND message_id = $2 AND state = 'sending'
                AND processed < now() - make_interval(secs => $3)",
        )
        .bind(consumer)
        .bind(id)
        .bind(stale_after.as_secs_f64())
        .execute(pool)
        .await
        .map_err(e)?;
        if taken.rows_affected() > 0 {
            return Ok(Claim::MaybeDone);
        }
        let state: Option<String> = sqlx::query_scalar(
            "SELECT state FROM headla_processed_messages WHERE consumer = $1 AND message_id = $2",
        )
        .bind(consumer)
        .bind(id)
        .fetch_optional(pool)
        .await
        .map_err(e)?;
        Ok(match state.as_deref() {
            Some("done") => Claim::Done,
            // Marked and not old: another run is on it. If the marker went between the statements
            // (released), the retry that follows finds it fresh.
            _ => Claim::InFlight,
        })
    }

    async fn record(&self, consumer: &str, id: &str) -> Result<(), String> {
        sqlx::query(
            "INSERT INTO headla_processed_messages (consumer, message_id, state) VALUES ($1, $2, 'done')
             ON CONFLICT (consumer, message_id) DO UPDATE SET state = 'done', processed = now()",
        )
        .bind(consumer)
        .bind(id)
        .execute(&self.db.pool)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
    }

    async fn release(&self, consumer: &str, id: &str) -> Result<(), String> {
        sqlx::query(
            "DELETE FROM headla_processed_messages
              WHERE consumer = $1 AND message_id = $2 AND state = 'sending'",
        )
        .bind(consumer)
        .bind(id)
        .execute(&self.db.pool)
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
    }
}
