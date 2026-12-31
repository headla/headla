//! The one offset system of the log export (issue #422): the activity list and the stored security events are both
//! lists read in `id` order, each sink holds one offset row per list in `headla_export_offsets`, and both are read
//! the same way:
//!
//! * [`take_after`] locks the sink's offset row (`FOR UPDATE SKIP LOCKED`, so two instances never send the same
//!   batch) and reads the rows after it and after what the sink says it holds (its floor);
//! * the read waits for every transaction that is still writing a row (`LOCK TABLE ... IN SHARE MODE`), so an id
//!   that was taken first and committed last is not skipped;
//! * a floor counts only when a row with that id exists: a sink ahead of the table (a restore, a reset sequence,
//!   two installations writing to one file) would otherwise move the offset past ids that do not exist yet, and
//!   the rows that later get them would be skipped and removed unsent;
//! * [`Held::commit`] moves the offset after the sink accepted the batch; dropping it rolls back;
//! * [`lowest`] is the offset every one of some sinks has reached, which a removal must not pass.

use crate::{db_err, Db, Tx};
use headla_core::ApiResult;
use sqlx::postgres::PgRow;
use sqlx::{AssertSqlSafe, FromRow};

/// A list the export reads in `id` order: its table, and the query that reads at most `$2` rows after the id `$1`.
#[derive(Debug)]
pub(super) struct List {
    pub table: &'static str,
    pub read: &'static str,
}

/// The lock on one sink's offset row, held until the sink accepted the rows read under it.
pub struct Held {
    tx: Tx,
    key: String,
}

impl std::fmt::Debug for Held {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Held").field("sink", &self.key).finish()
    }
}

impl Held {
    /// The sink accepted the rows up to `last`: move its offset there and commit.
    pub async fn commit(mut self, last: i64) -> ApiResult<()> {
        move_offset(&mut self.tx, &self.key, last).await?;
        self.tx.commit().await.map_err(|e| db_err(e, true))
    }
}

async fn move_offset(tx: &mut Tx, key: &str, to: i64) -> ApiResult<()> {
    sqlx::query("UPDATE headla_export_offsets SET last_id = $2, updated = now() WHERE sink = $1")
        .bind(key)
        .bind(to)
        .execute(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))?;
    Ok(())
}

/// The next rows of `list` for the offset `key`, after the offset and after `floor` (what the sink says it holds:
/// a file that holds more after a crash), at most `limit`, with the lock on the offset. None when there is nothing
/// new or another instance is sending to this sink right now.
pub(super) async fn take_after<T>(
    db: &Db,
    list: &List,
    key: &str,
    floor: i64,
    limit: i64,
) -> ApiResult<Option<(Held, Vec<T>)>>
where
    T: for<'r> FromRow<'r, PgRow> + Send + Unpin,
{
    let mut tx = db.begin().await?;
    sqlx::query("INSERT INTO headla_export_offsets (sink) VALUES ($1) ON CONFLICT DO NOTHING")
        .bind(key)
        .execute(&mut *tx)
        .await
        .map_err(|e| db_err(e, true))?;
    let offset: Option<i64> = sqlx::query_scalar(
        "SELECT last_id FROM headla_export_offsets WHERE sink = $1 FOR UPDATE SKIP LOCKED",
    )
    .bind(key)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|e| db_err(e, true))?;
    let Some(offset) = offset else {
        return Ok(None);
    };
    let start = start(&mut tx, list, offset, floor).await?;
    let rows = read_after(db, list, start, limit).await?;
    if !rows.is_empty() {
        return Ok(Some((
            Held {
                tx,
                key: key.into(),
            },
            rows,
        )));
    }
    // The sink holds more than the offset says (a crash between its write and the offset): catch the offset up,
    // so a removal is not held back by a row that is already there.
    if start > offset {
        move_offset(&mut tx, key, start).await?;
        tx.commit().await.map_err(|e| db_err(e, true))?;
    }
    Ok(None)
}

/// Where the read starts: the offset, or the sink's floor when it is ahead and names a row of the list.
async fn start(tx: &mut Tx, list: &List, offset: i64, floor: i64) -> ApiResult<i64> {
    if floor <= offset {
        return Ok(offset);
    }
    let sql = format!("SELECT EXISTS (SELECT 1 FROM {} WHERE id = $1)", list.table);
    let known: bool = sqlx::query_scalar(AssertSqlSafe(sql))
        .bind(floor)
        .fetch_one(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))?;
    Ok(if known { floor } else { offset })
}

/// The rows after `after`, once every transaction that was writing one has ended: the table is locked against
/// writers for the length of the read, so no row commits below one that was read.
async fn read_after<T>(db: &Db, list: &List, after: i64, limit: i64) -> ApiResult<Vec<T>>
where
    T: for<'r> FromRow<'r, PgRow> + Send + Unpin,
{
    let mut tx = db.begin().await?;
    let lock = format!("LOCK TABLE {} IN SHARE MODE", list.table);
    sqlx::query(AssertSqlSafe(lock))
        .execute(&mut *tx)
        .await
        .map_err(|e| db_err(e, true))?;
    let rows = sqlx::query_as::<_, T>(list.read)
        .bind(after)
        .bind(limit)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| db_err(e, true))?;
    tx.commit().await.map_err(|e| db_err(e, true))?;
    Ok(rows)
}

/// The lowest offset of `keys` (0 for one that never sent); `None` for no key at all.
pub(super) async fn lowest(db: &Db, keys: &[String]) -> ApiResult<Option<i64>> {
    let offsets: Vec<i64> = sqlx::query_scalar(
        "SELECT coalesce(o.last_id, 0) FROM unnest($1::text[]) AS k(sink)
         LEFT JOIN headla_export_offsets o ON o.sink = k.sink",
    )
    .bind(keys)
    .fetch_all(&db.pool)
    .await
    .map_err(|e| db_err(e, true))?;
    Ok(offsets.into_iter().min())
}
