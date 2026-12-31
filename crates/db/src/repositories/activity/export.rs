//! What the log export reads and remembers (OWASP ASVS 5.0.0 V16.4.3: logs are sent to a logically
//! separate system; OWASP Logging Cheat Sheet, "Attacks on Logs": protect logs by sending them to a
//! place the application cannot write to). The exporter (`headla::export`) sends the activity list
//! to a sink in batches; this is the part that touches PostgreSQL:
//!
//! * [`PgExport::take`] reads the entries after the sink's offset (`headla_export_offsets`) with the
//!   offset system the security events share (`offset.rs`: the row lock, the read that waits for
//!   writers, the floor of the sink);
//! * [`Batch::commit`] moves the offset and ends the transaction, after the sink accepted the batch;
//!   dropping a [`Batch`] rolls back and the next pass sends the same entries again (at least once,
//!   never lost);
//! * [`PgExport::exported_to`] says up to which id every sink has sent, which retention must respect.

use super::offset::{self, Held, List};
use super::security::SecurityBatchOps;
use crate::Db;
use async_trait::async_trait;
use headla_core::ApiResult;
use serde::Serialize;
use serde_json::Value;
use sqlx::FromRow;

/// One entry of the activity list as it is exported: the id is the order and the offset.
#[derive(Debug, Clone, PartialEq, Serialize, FromRow)]
pub struct Entry {
    pub id: i64,
    pub action: String,
    #[sqlx(rename = "user_id")]
    pub user: Option<String>,
    /// RFC 3339, UTC.
    pub time: String,
    pub collection: String,
    pub item: String,
    #[sqlx(rename = "ip_address")]
    pub ip: Option<String>,
    pub user_agent: Option<String>,
    #[sqlx(rename = "request_id")]
    pub request: Option<String>,
    pub before: Option<Value>,
    pub after: Option<Value>,
}

/// The activity list as the export reads it.
const ACTIVITY: List = List {
    table: "headla_activity",
    read: "SELECT id, action, user_id, to_char(\"timestamp\" AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') AS time,
        collection, item, ip_address, user_agent, request_id, before, after
     FROM headla_activity WHERE id > $1 ORDER BY id LIMIT $2",
};

/// A batch of entries and the lock on the sink's offset row.
#[derive(Debug)]
pub struct Batch {
    held: Held,
    /// The entries, in order; never empty.
    pub entries: Vec<Entry>,
}

impl Batch {
    /// The sink accepted the entries: move its offset to the last of them and commit.
    pub async fn commit(self) -> ApiResult<()> {
        let last = self.entries.last().map_or(0, |e| e.id);
        self.held.commit(last).await
    }
}

#[derive(Debug, Clone)]
pub struct PgExport {
    pub db: Db,
}

impl PgExport {
    /// The next entries for `sink`, after its offset and after `floor` (what the sink says it has
    /// already: a file that holds more than the offset says, after a crash; it counts only when it names
    /// an entry), at most `limit`. None when there is nothing new or another instance is sending to this
    /// sink right now.
    pub async fn take(&self, sink: &str, floor: i64, limit: i64) -> ApiResult<Option<Batch>> {
        let taken = offset::take_after(&self.db, &ACTIVITY, sink, floor, limit).await?;
        Ok(taken.map(|(held, entries)| Batch { held, entries }))
    }

    /// The id up to which every one of `sinks` has sent (the lowest offset; 0 for a sink that never
    /// sent), which retention must not pass. 0 for no sink at all is not asked: the caller passes
    /// `None` to the retention when no exporter is on.
    pub async fn exported_to(&self, sinks: &[String]) -> ApiResult<i64> {
        Ok(offset::lowest(&self.db, sinks).await?.unwrap_or(0))
    }
}

/// What the exporter (`headla_services::activity::export`) needs from the database: the next batch for a
/// sink, and how far every sink has sent. [`PgExport`] is the PostgreSQL implementation; the exporter
/// holds the trait, so it names no table.
#[async_trait]
pub trait ExportRepository: Send + Sync {
    /// See [`PgExport::take`].
    async fn take(
        &self,
        sink: &str,
        floor: i64,
        limit: i64,
    ) -> ApiResult<Option<Box<dyn ExportBatch>>>;

    /// See [`PgExport::exported_to`].
    async fn exported_to(&self, sinks: &[String]) -> ApiResult<i64>;

    /// Store security events (JSON objects without the order) in order. See [`PgExport::append_security`].
    async fn append_security(&self, lines: &[String]) -> ApiResult<()>;

    /// See [`PgExport::take_security`].
    async fn take_security(
        &self,
        sink: &str,
        floor: i64,
        limit: i64,
    ) -> ApiResult<Option<Box<dyn SecurityBatchOps>>>;

    /// See [`PgExport::forget_security`].
    async fn forget_security(&self, sinks: &[String]) -> ApiResult<i64>;
}

/// A batch the exporter holds until the sink has accepted it.
#[async_trait]
pub trait ExportBatch: Send {
    /// The entries, in order; never empty.
    fn entries(&self) -> &[Entry];

    /// The sink accepted the entries: move its offset and commit. Dropping the batch rolls back.
    async fn commit(self: Box<Self>) -> ApiResult<()>;
}

#[async_trait]
impl ExportRepository for PgExport {
    async fn take(
        &self,
        sink: &str,
        floor: i64,
        limit: i64,
    ) -> ApiResult<Option<Box<dyn ExportBatch>>> {
        let batch = PgExport::take(self, sink, floor, limit).await?;
        Ok(batch.map(|b| Box::new(b) as Box<dyn ExportBatch>))
    }

    async fn exported_to(&self, sinks: &[String]) -> ApiResult<i64> {
        PgExport::exported_to(self, sinks).await
    }

    async fn append_security(&self, lines: &[String]) -> ApiResult<()> {
        PgExport::append_security(self, lines).await
    }

    async fn take_security(
        &self,
        sink: &str,
        floor: i64,
        limit: i64,
    ) -> ApiResult<Option<Box<dyn SecurityBatchOps>>> {
        let batch = PgExport::take_security(self, sink, floor, limit).await?;
        Ok(batch.map(|b| Box::new(b) as Box<dyn SecurityBatchOps>))
    }

    async fn forget_security(&self, sinks: &[String]) -> ApiResult<i64> {
        PgExport::forget_security(self, sinks).await
    }
}

#[async_trait]
impl ExportBatch for Batch {
    fn entries(&self) -> &[Entry] {
        &self.entries
    }

    async fn commit(self: Box<Self>) -> ApiResult<()> {
        Batch::commit(*self).await
    }
}
