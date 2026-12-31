//! What the log export reads and remembers for the security events (issue #122; OWASP ASVS 5.0.0 V16.4.3:
//! logs are sent to a logically separate system). The events are rows of `headla_security_events`, written
//! by the exporter before it sends them, so a process that is killed after a write still sends them after
//! its restart. The offset of each sink is a row of `headla_export_offsets` under the key `security:<sink>`,
//! apart from the activity offset of the same sink, and it moves in the same transaction as a delivery:
//!
//! * [`PgExport::append_security`] stores the events in order, in one statement;
//! * [`PgExport::take_security`] reads the rows after the sink's security offset with the offset system the
//!   activity list shares (`offset.rs`);
//! * [`SecurityBatch::commit`] moves the offset after the sink accepted the batch;
//! * [`PgExport::forget_security`] removes the rows that every sink has sent (`headla_forget_security_events`).

use super::export::PgExport;
use super::offset::{self, Held, List};
use crate::db_err;
use async_trait::async_trait;
use headla_core::ApiResult;

/// The stored security events as the export reads them.
const SECURITY: List = List {
    table: "headla_security_events",
    read: "SELECT id, line FROM headla_security_events WHERE id > $1 ORDER BY id LIMIT $2",
};

/// One stored security event: its id is the order and the offset, `line` its JSON object without the order.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct SecurityEvent {
    pub id: i64,
    pub line: String,
}

/// The key of a sink's security offset in `headla_export_offsets`.
pub fn offset_key(sink: &str) -> String {
    format!("security:{sink}")
}

/// A batch of security events and the lock on the sink's security offset row.
#[derive(Debug)]
pub struct SecurityBatch {
    held: Held,
    /// The events, in order; never empty.
    pub events: Vec<SecurityEvent>,
}

impl SecurityBatch {
    /// The sink accepted the events: move its security offset to the last of them and commit.
    pub async fn commit(self) -> ApiResult<()> {
        let last = self.events.last().map_or(0, |e| e.id);
        self.held.commit(last).await
    }
}

impl PgExport {
    /// Store security events in order, in one statement (their ids follow the order of `lines`).
    pub async fn append_security(&self, lines: &[String]) -> ApiResult<()> {
        sqlx::query(
            "INSERT INTO headla_security_events (line)
             SELECT line FROM unnest($1::text[]) WITH ORDINALITY AS t(line, n) ORDER BY n",
        )
        .bind(lines)
        .execute(&self.db.pool)
        .await
        .map_err(|e| db_err(e, true))?;
        Ok(())
    }

    /// The next security events for `sink`, after its security offset and after `floor` (what the sink
    /// says it has: a file that holds more after a crash; it counts only when it names a stored event), at
    /// most `limit`. None when there is nothing new or another instance is sending to this sink right now.
    pub async fn take_security(
        &self,
        sink: &str,
        floor: i64,
        limit: i64,
    ) -> ApiResult<Option<SecurityBatch>> {
        let key = offset_key(sink);
        let taken = offset::take_after(&self.db, &SECURITY, &key, floor, limit).await?;
        Ok(taken.map(|(held, events)| SecurityBatch { held, events }))
    }

    /// Remove the security events that every one of `sinks` has sent (the lowest security offset; a sink
    /// that never sent holds them all). Returns how many went.
    pub async fn forget_security(&self, sinks: &[String]) -> ApiResult<i64> {
        let keys: Vec<String> = sinks.iter().map(|s| offset_key(s)).collect();
        let Some(lowest) = offset::lowest(&self.db, &keys).await? else {
            return Ok(0);
        };
        sqlx::query_scalar("SELECT headla_forget_security_events($1)")
            .bind(lowest)
            .fetch_one(&self.db.pool)
            .await
            .map_err(|e| db_err(e, true))
    }
}

/// What the exporter needs of a security batch: its events, and the commit after the sink accepted them.
#[async_trait]
pub trait SecurityBatchOps: Send {
    /// The events, in order; never empty.
    fn events(&self) -> &[SecurityEvent];

    /// The sink accepted the events: move its offset and commit.
    async fn commit(self: Box<Self>) -> ApiResult<()>;
}

#[async_trait]
impl SecurityBatchOps for SecurityBatch {
    fn events(&self) -> &[SecurityEvent] {
        &self.events
    }

    async fn commit(self: Box<Self>) -> ApiResult<()> {
        SecurityBatch::commit(*self).await
    }
}
