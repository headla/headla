//! Transactions: plain ones for system work, request ones that run as the
//! caller (claims set, database role switched so row-level security applies),
//! and committing a change together with its activity-log entry.

use crate::repositories::{auth::one_time::store_link, items::revision_write, jobs::outbox};
use crate::rls::{self, Turn};
use crate::{db_err, ddl, Db};
use headla_core::*;
use sqlx::pool::PoolConnection;
use sqlx::{Connection, PgConnection, Postgres, Transaction};
use std::ops::{Deref, DerefMut};
use tokio::runtime::Handle;
use tracing::Instrument;

pub type Tx = Transaction<'static, Postgres>;

/// A transaction that ends with [`commit`] or [`ChangeTx::commit`], or is undone when it is dropped. One begun with `Db::begin_in_turn`
/// keeps its turn until PostgreSQL has ended it (`rls/turns.rs`), also when its client goes away: a statement that waits for a table goes on
/// waiting then, and holds its connection. A commit that has begun is carried out.
#[derive(Debug)]
pub struct ChangeTx {
    /// There until the change ends.
    tx: Option<Tx>,
    turn: Option<Turn>,
}

/// Why a change always has its transaction: only `commit` and `drop` take it, and both end the change.
const NOT_ENDED: &str = "the change has not ended";

impl ChangeTx {
    pub(crate) fn in_turn(tx: Tx, turn: Turn) -> Self {
        Self {
            tx: Some(tx),
            turn: Some(turn),
        }
    }

    /// The commit of a change that has a turn is a task of its own, so the turn stays taken until it is done, whoever waits for it.
    pub(crate) async fn commit(mut self) -> ApiResult<()> {
        let tx = self.tx.take().expect(NOT_ENDED);
        let Some(turn) = self.turn.take() else {
            return tx.commit().await.map_err(|e| db_err(e, true));
        };
        let end = async move {
            let done = tx.commit().await.map_err(|e| db_err(e, true));
            drop(turn);
            done
        };
        let done = tokio::spawn(end.in_current_span()).await;
        done.map_err(|e| ApiError::internal(e.to_string()))?
    }
}

impl Drop for ChangeTx {
    /// Undo the change, and give its turn back once PostgreSQL has ended the statement it was at. The connection is taken until then: were
    /// the turn free at once, a few requests given up behind one long write would hold every connection (issue #1680).
    fn drop(&mut self) {
        let Some(turn) = self.turn.take() else {
            return;
        };
        if let (Some(tx), Ok(runtime)) = (self.tx.take(), Handle::try_current()) {
            runtime.spawn(async move {
                // This fails when the statement that was given up ended with an error (PostgreSQL has undone the transaction then, and dropping
                // it sends the rest), or when the connection is gone.
                let _ = tx.rollback().await;
                drop(turn);
            });
        }
    }
}

impl From<Tx> for ChangeTx {
    /// A change that needs no turn.
    fn from(tx: Tx) -> Self {
        Self {
            tx: Some(tx),
            turn: None,
        }
    }
}

impl Deref for ChangeTx {
    type Target = Tx;

    fn deref(&self) -> &Tx {
        self.tx.as_ref().expect(NOT_ENDED)
    }
}

impl DerefMut for ChangeTx {
    fn deref_mut(&mut self) -> &mut Tx {
        self.tx.as_mut().expect(NOT_ENDED)
    }
}

/// Every entry gets a time-ordered key from Headla (`system_id`, issue #286); `id` stays the counter the log export resumes from.
const INSERT_ACTIVITY: &str = "INSERT INTO headla_activity (action, user_id, collection, item, ip_address, user_agent, request_id, before, after, key)
     VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10::uuid)";

impl Db {
    /// In a request, PostgreSQL ends a statement of it that takes too long, a wait for a lock too (see `request_time`).
    pub async fn begin(&self) -> ApiResult<Tx> {
        self.pool.begin().await.map_err(|e| db_err(e, true))
    }

    /// A transaction that changes nothing and whose every query sees the database as it is at the first one.
    pub async fn read_of_one_moment(&self) -> ApiResult<Tx> {
        let begin = "BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY";
        let tx = self.pool.begin_with(begin).await;
        tx.map_err(|e| db_err(e, false))
    }

    /// A transaction that runs as the caller: their claims are set (see `rls::claims`) and, unless they
    /// are a superuser, the database role is switched so RLS applies.
    pub async fn request_tx(&self, caller: &Caller) -> ApiResult<Tx> {
        let mut tx = self.begin().await?;
        run_as(&mut tx, caller).await?;
        Ok(tx)
    }

    /// A connection of the pool, for a read that may give it up ([`end_read`]).
    pub(crate) async fn connection(&self) -> ApiResult<PoolConnection<Postgres>> {
        self.pool.acquire().await.map_err(|e| db_err(e, true))
    }
}

/// [`Db::request_tx`] on a connection of one's own.
pub(crate) async fn begin_as<'c>(
    conn: &'c mut PgConnection,
    caller: &Caller,
) -> ApiResult<Transaction<'c, Postgres>> {
    let mut tx = conn.begin().await.map_err(|e| db_err(e, true))?;
    run_as(&mut tx, caller).await?;
    Ok(tx)
}

/// The rest of the transaction of `conn` runs as the caller.
async fn run_as(conn: &mut PgConnection, caller: &Caller) -> ApiResult<()> {
    rls::claims::set(conn, &caller.claims()).await?;
    if !caller.superuser {
        ddl::run(conn, ddl::set_local_role(caller.db_role()))
            .await
            .map_err(|e| db_err(e, true))?;
    }
    Ok(())
}

/// How a read ended, for its connection.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Ended {
    /// Every row was read: the connection is ready for the next work.
    Whole,
    /// The rows were too much, and PostgreSQL is still sending the others (issue #1687). The connection has to be closed: it could be used
    /// again only after all of them were read and thrown away.
    HalfWay,
}

/// Did the read that answered `out` end before its last row? Its connection has to be closed then (see [`Ended::HalfWay`]).
pub(crate) fn half_way<T>(out: &ApiResult<T>) -> bool {
    matches!(out, Err(ApiError::TooManyItems(_)))
}

/// End the transaction of a read that answered `out`.
pub(crate) async fn end_read<T>(tx: Transaction<'_, Postgres>, out: &ApiResult<T>) -> Ended {
    if half_way(out) {
        return Ended::HalfWay;
    }
    let _ = tx.rollback().await;
    Ended::Whole
}

/// Write the jobs, links and event a change carries, in the transaction of the change: the
/// transactional outbox pattern. They exist if and only if the change commits. The draft it makes live goes with it, and the scheduled
/// change that it is ends with it (in this order: a rename of a field writes the drafts first too).
async fn attached(tx: &mut Tx, audit: &Audit) -> ApiResult<()> {
    for link in &audit.attach.links {
        store_link(tx, link).await?;
    }
    for job in &audit.attach.jobs {
        outbox::insert_job(tx, job).await?;
    }
    if let Some(name) = &audit.attach.event {
        outbox::insert_event(tx, name, audit).await?;
    }
    if let Some(version) = audit.attach.draft {
        revision_write::take_draft(tx, audit, version).await?;
    }
    if let Some(id) = audit.attach.schedule {
        revision_write::end_schedule(tx, id).await?;
    }
    Ok(())
}

/// Write an activity entry on its own (nothing else changed, so the revision stays), with what
/// the entry carries, and commit.
pub async fn log_only(mut tx: Tx, audit: &Audit) -> ApiResult<()> {
    insert_activity(&mut tx, audit).await?;
    attached(&mut tx, audit).await?;
    tx.commit().await.map_err(|e| db_err(e, true))
}

async fn insert_activity(tx: &mut Tx, audit: &Audit) -> ApiResult<()> {
    sqlx::query(INSERT_ACTIVITY)
        .bind(&audit.action)
        .bind(&audit.user)
        .bind(&audit.collection)
        .bind(audit.item.as_deref().unwrap_or(""))
        .bind(&audit.ip)
        .bind(&audit.agent)
        .bind(&audit.request)
        .bind(&audit.before)
        .bind(&audit.after)
        .bind(headla_core::items::system_id())
        .execute(&mut **tx)
        .await
        .map(|_| ())
        .map_err(|e| db_err(e, true))
}

/// System tables are written as the connection user, not the request role.
async fn as_system(tx: &mut Tx) -> ApiResult<()> {
    let reset = sqlx::query("RESET ROLE").execute(&mut **tx).await;
    reset.map(|_| ()).map_err(|e| db_err(e, true))
}

/// The activity entry of one change, the revision it makes, and what the entry carries.
async fn record(tx: &mut Tx, audit: &Audit) -> ApiResult<()> {
    insert_activity(tx, audit).await?;
    revision_write::keep(tx, audit).await?;
    attached(tx, audit).await
}

/// Write the activity entry of one change of a batch at once, then go on as `caller`: the entry holds the whole row, so a batch of many
/// large items never keeps all of them in memory. `commit_all` with no entries ends the batch.
pub(crate) async fn record_as(tx: &mut Tx, caller: &Caller, audit: &Audit) -> ApiResult<()> {
    as_system(tx).await?;
    record(tx, audit).await?;
    if caller.superuser {
        return Ok(());
    }
    ddl::run(tx, ddl::set_local_role(caller.db_role()))
        .await
        .map_err(|e| db_err(e, true))
}

/// Write the activity entry, bump the revision and commit.
pub async fn commit(tx: impl Into<ChangeTx>, audit: &Audit) -> ApiResult<()> {
    commit_all(tx, std::slice::from_ref(audit)).await
}

/// Write the activity entry of every change of a batch, bump the revision once and commit: all of them or none.
pub async fn commit_all(tx: impl Into<ChangeTx>, audits: &[Audit]) -> ApiResult<()> {
    let mut tx = tx.into();
    as_system(&mut tx).await?;
    for audit in audits {
        record(&mut tx, audit).await?;
    }
    sqlx::query("UPDATE headla_settings SET revision = revision + 1 WHERE id = 1")
        .execute(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))?;
    tx.commit().await
}
