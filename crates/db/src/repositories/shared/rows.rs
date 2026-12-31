//! The row loops the repositories share (issue #531): read rows built as JSON by the query into their types, and run one
//! audited change in its own transaction, committed with its activity entry only when it changed a row.

use crate::tx::half_way;
use crate::{commit, db_err, ChangeTx, Db, Tx};
use futures::TryStreamExt;
use headla_core::*;
use serde::de::DeserializeOwned;
use serde_json::Value;
use sqlx::postgres::PgArguments;
use sqlx::query::{Query, QueryScalar};
use sqlx::{IntoArguments, PgConnection, Postgres};

/// A query that reads one JSON value per row.
pub(crate) type JsonQuery<'q> = QueryScalar<'q, Postgres, Value, PgArguments>;

/// The query of `sql` (built from constants and checked names only), reading one JSON value per row.
pub(crate) fn json_query(sql: String) -> JsonQuery<'static> {
    sqlx::query_scalar::<Postgres, Value>(sqlx::AssertSqlSafe(sql))
}

/// Every row of `q` as `T`; a row that does not read as `T` is left out.
pub(crate) async fn json_all<T: DeserializeOwned>(db: &Db, q: JsonQuery<'_>) -> ApiResult<Vec<T>> {
    let found = q.fetch_all(&db.pool).await;
    let rows = found.map_err(|e| db_err(e, false))?;
    Ok(rows.into_iter().filter_map(parse).collect())
}

/// The entries `q` lists for an answer, each a JSON object, read one after the other: the one that is too much ends the read (issue #1723),
/// and the connection is closed then, because PostgreSQL is still sending the others.
pub(crate) async fn json_entries<A>(
    db: &Db,
    q: QueryScalar<'_, Postgres, Value, A>,
) -> ApiResult<Vec<Value>>
where
    A: IntoArguments<Postgres> + Send,
{
    let mut conn = db.connection().await?;
    let mut kept = Kept::new(Keep::entries());
    let out = keep_rows(&mut conn, q, &mut kept).await;
    if half_way(&out) {
        drop(conn.detach());
    }
    out?;
    Ok(kept.into_rows().into_iter().map(Value::Object).collect())
}

/// Read the JSON objects of `q` into `kept`, one row after the other: the row that is too much ends the read, and the ones after it are not
/// read.
pub(crate) async fn keep_rows<A>(
    conn: &mut PgConnection,
    q: QueryScalar<'_, Postgres, Value, A>,
    kept: &mut Kept,
) -> ApiResult<()>
where
    A: IntoArguments<Postgres> + Send,
{
    let mut rows = q.fetch(conn);
    while let Some(row) = rows.try_next().await.map_err(|e| db_err(e, false))? {
        if let Value::Object(row) = row {
            kept.add(row)?;
        }
    }
    Ok(())
}

/// The row of `q` as `T`, if there is one and it reads as `T`.
pub(crate) async fn json_one<T: DeserializeOwned>(
    db: &Db,
    q: JsonQuery<'_>,
) -> ApiResult<Option<T>> {
    let row = q
        .fetch_optional(&db.pool)
        .await
        .map_err(|e| db_err(e, false))?;
    Ok(row.and_then(parse))
}

/// A JSON value as `T`, or nothing when it does not read as one.
pub(crate) fn parse<T: DeserializeOwned>(v: Value) -> Option<T> {
    serde_json::from_value(v).ok()
}

/// Run the change `q` in a transaction of its own and commit it with `audit` when it changed a row; false when it changed
/// none (and nothing is written).
pub(crate) async fn audited_change(
    db: &Db,
    q: Query<'_, Postgres, PgArguments>,
    audit: &Audit,
) -> ApiResult<bool> {
    change_and_commit(db.begin().await?, q, audit, |e| db_err(e, true)).await
}

/// [`audited_change`] in a transaction the caller began, which ends here. `refused` says what the database refused: a statement can have
/// words of its own for it.
pub(crate) async fn change_and_commit(
    tx: impl Into<ChangeTx>,
    q: Query<'_, Postgres, PgArguments>,
    audit: &Audit,
    refused: fn(sqlx::Error) -> ApiError,
) -> ApiResult<bool> {
    let mut tx = tx.into();
    let done = q.execute(&mut **tx).await.map_err(refused)?.rows_affected() > 0;
    if done {
        commit(tx, audit).await?;
    }
    Ok(done)
}

/// Run the change `q` on its own, not audited; false when it changed no row.
pub(crate) async fn changed_any(db: &Db, q: Query<'_, Postgres, PgArguments>) -> ApiResult<bool> {
    q.execute(&db.pool)
        .await
        .map(|r| r.rows_affected() > 0)
        .map_err(|e| db_err(e, true))
}

/// Run the insert `q` in a transaction of its own and commit it with `audit`.
pub(crate) async fn audited_insert(
    db: &Db,
    q: Query<'_, Postgres, PgArguments>,
    audit: &Audit,
) -> ApiResult<()> {
    let mut tx = db.begin().await?;
    q.execute(&mut *tx).await.map_err(|e| db_err(e, true))?;
    commit(tx, audit).await
}

/// A change run inside a transaction the caller holds: `query(..).bind(..).run_in(tx).await`.
pub(crate) trait RunIn {
    /// Run the change in `tx`; what it changed is not counted.
    fn run_in(self, tx: &mut Tx) -> impl std::future::Future<Output = ApiResult<()>> + Send;
}

impl RunIn for Query<'_, Postgres, PgArguments> {
    async fn run_in(self, tx: &mut Tx) -> ApiResult<()> {
        self.execute(&mut **tx)
            .await
            .map(|_| ())
            .map_err(|e| db_err(e, true))
    }
}
