//! Counting rows, and the small system reads around items.

use super::{fetch_on, table};
use crate::error::no_such_table;
use crate::{db_err, Db};
use headla_core::*;
use sea_query::{Alias, Condition, Expr, PostgresQueryBuilder, Query as Sq, SelectStatement};
use sea_query_sqlx::SqlxBinder;
use sqlx::{AssertSqlSafe, PgConnection, Postgres};

pub fn select_count(coll: &str, cond: Condition) -> SelectStatement {
    Sq::select()
        .expr(Expr::cust("count(*)"))
        .from_as(table(coll), Alias::new("t0"))
        .cond_where(cond)
        .to_owned()
}

pub async fn count_on(conn: &mut PgConnection, sel: SelectStatement) -> ApiResult<i64> {
    let (sql, values) = sel.build_sqlx(PostgresQueryBuilder);
    sqlx::query_scalar_with::<Postgres, i64, _>(AssertSqlSafe(sql), values)
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| db_err(e, false))
}

impl Db {
    /// Run a SELECT returning one jsonb object per row, as the connection user (system work).
    pub async fn fetch_items(&self, sel: SelectStatement) -> ApiResult<Vec<Item>> {
        let mut conn = self.pool.acquire().await.map_err(|e| db_err(e, false))?;
        fetch_on(&mut conn, sel).await
    }

    /// Does the collection hold an item, as the connection user sees it? It reads no more than one, however many there are (issue #1603).
    pub async fn has_items(&self, coll: &str) -> ApiResult<bool> {
        let first = Sq::select()
            .expr(Expr::val(1))
            .from_as(table(coll), Alias::new("t0"))
            .to_owned();
        let (sql, values) = Sq::select()
            .expr(Expr::exists(first))
            .build_sqlx(PostgresQueryBuilder);
        sqlx::query_scalar_with::<Postgres, bool, _>(AssertSqlSafe(sql), values)
            .fetch_one(&self.pool)
            .await
            .map_err(|e| db_err(e, false))
    }
}

/// Id of the item in a single-item collection, if it exists.
pub(crate) async fn single_item_id(db: &Db, coll: &str) -> ApiResult<Option<Key>> {
    let (sql, values) = Sq::select()
        .expr(Expr::cust("CAST(t0.\"id\" AS text)"))
        .from_as(table(coll), Alias::new("t0"))
        .order_by(Alias::new("id"), sea_query::Order::Asc)
        .limit(1)
        .build_sqlx(PostgresQueryBuilder);
    let text = sqlx::query_scalar_with::<Postgres, String, _>(AssertSqlSafe(sql), values)
        .fetch_optional(&db.pool)
        .await;
    // A collection without a table looks like one the caller may not see; every other failure says what it is (issue #1631).
    let text = text.map_err(|e| {
        if no_such_table(&e) {
            ApiError::forbidden()
        } else {
            db_err(e, false)
        }
    })?;
    Ok(text.and_then(|t| Key::read(&t)))
}
