//! `count=estimate` (issue #525): the rows the planner expects the filter and the search to find (`EXPLAIN`, the top plan
//! node's `Plan Rows`), read from the table's statistics and never by reading the rows, so it costs a fraction of a
//! millisecond on any size. It is planned as the caller, so the caller's row policies are part of the estimate.

use crate::db_err;
use crate::repositories::items::table;
use async_trait::async_trait;
use headla_core::ApiResult;
use sea_query::{Alias, Condition, Expr, PostgresQueryBuilder, Query};
use sea_query_sqlx::{SqlxBinder, SqlxValues};
use serde_json::Value;
use sqlx::{AssertSqlSafe, PgConnection, Postgres};

headla_core::registry_entry! {
    /// The count.
    Estimate: "estimate", order 30
}

/// The rows of the top node of a plan written as JSON (`EXPLAIN (FORMAT JSON)`), rounded; 0 when the plan has none.
pub(crate) fn plan_rows(plan: &Value) -> i64 {
    let rows = plan[0]["Plan"]["Plan Rows"].as_f64().unwrap_or(0.0);
    rows.round().clamp(0.0, i64::MAX as f64) as i64
}

/// The plan of the statement `sql` with its `values`, written as JSON. The statement itself does not run.
pub(crate) async fn explain(
    conn: &mut PgConnection,
    (sql, values): (String, SqlxValues),
) -> ApiResult<Value> {
    let explain = format!("EXPLAIN (FORMAT JSON) {sql}");
    let plan = sqlx::query_scalar_with::<Postgres, sqlx::types::Json<Value>, _>(AssertSqlSafe(explain), values)
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| db_err(e, false))?;
    Ok(plan.0)
}

/// The plan of a read of the rows of `coll` (alias `t0`) that `cond` leaves.
pub(crate) async fn plan_of(
    conn: &mut PgConnection,
    coll: &str,
    cond: &Condition,
) -> ApiResult<Value> {
    let read = Query::select()
        .expr(Expr::cust("1"))
        .from_as(table(coll), Alias::new("t0"))
        .cond_where(cond.clone())
        .build_sqlx(PostgresQueryBuilder);
    explain(conn, read).await
}

#[async_trait]
impl super::CountSql for Estimate {
    async fn count(&self, conn: &mut PgConnection, coll: &str, cond: &Condition) -> ApiResult<i64> {
        Ok(plan_rows(&plan_of(conn, coll, cond).await?))
    }
}

#[cfg(test)]
mod tests {
    use super::plan_rows;
    use serde_json::json;

    #[test]
    fn the_estimate_is_the_rows_of_the_top_plan_node() {
        let plan = json!([{"Plan": {"Node Type": "Seq Scan", "Plan Rows": 1333332.6}}]);
        assert_eq!(plan_rows(&plan), 1_333_333);
        assert_eq!(plan_rows(&json!([{"Plan": {}}])), 0);
        assert_eq!(plan_rows(&json!([{"Plan": {"Plan Rows": -3.0}}])), 0);
    }
}
