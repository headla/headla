//! Running a SELECT that reads items: the rows come one after the other, so a read whose rows are too much (issue #1687) ends at the one that
//! passes the limit, with the others never in memory.

use crate::repositories::shared::rows::keep_rows;
use headla_core::*;
use sea_query::{PostgresQueryBuilder, SelectStatement};
use sea_query_sqlx::SqlxBinder;
use serde_json::Value;
use sqlx::{AssertSqlSafe, PgConnection, Postgres};

/// Run a SELECT that returns one jsonb object per row.
pub async fn fetch_on(conn: &mut PgConnection, sel: SelectStatement) -> ApiResult<Vec<Item>> {
    let mut rows = Kept::new(Keep::whole());
    fetch_kept(conn, sel, &mut rows).await?;
    Ok(rows.into_rows())
}

/// [`fetch_on`] into `kept`, one row after the other: the row that is too much ends the read, and the ones after it are not read.
pub(super) async fn fetch_kept(
    conn: &mut PgConnection,
    sel: SelectStatement,
    kept: &mut Kept,
) -> ApiResult<()> {
    let (sql, values) = sel.build_sqlx(PostgresQueryBuilder);
    let rows = sqlx::query_scalar_with::<Postgres, Value, _>(AssertSqlSafe(sql), values);
    keep_rows(conn, rows, kept).await
}
