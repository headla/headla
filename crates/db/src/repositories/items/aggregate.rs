//! `aggregate[...]`: count, countDistinct, sum, avg, min and max in one query.

use super::table;
use crate::db_err;
use crate::query::{needs_column, tcol};
use headla_core::*;
use sea_query::{Alias, Condition, Expr, PostgresQueryBuilder, Query as Sq};
use sea_query_sqlx::SqlxBinder;
use serde_json::{json, Map, Value};
use sqlx::{AssertSqlSafe, PgConnection};

/// The select expression for one (function, field) pair.
fn expression(c: &Collection, func: &str, field: &str) -> ApiResult<Expr> {
    if field == "*" {
        if func != "count" {
            return Err(ApiError::invalid_query(format!(
                "\"{func}\" needs a field name, not \"*\"."
            )));
        }
        return Ok(Expr::cust("to_jsonb(count(*))"));
    }
    let unknown = || ApiError::invalid_query(items::unknown::aggregate_field(field));
    let f = c.field(field).ok_or_else(unknown)?;
    needs_column(f, "aggregate")?;
    let tpl = match func {
        "count" => "to_jsonb(count($1))",
        "countDistinct" => "to_jsonb(count(DISTINCT $1))",
        "sum" => "to_jsonb(sum($1))",
        "avg" => "to_jsonb(avg($1))",
        "min" => "to_jsonb(min($1))",
        "max" => "to_jsonb(max($1))",
        _ => {
            return Err(ApiError::invalid_query(format!(
                "Unknown aggregate function \"{func}\"."
            )))
        }
    };
    Ok(Expr::cust_with_exprs(tpl, [tcol("t0", &f.field)]))
}

/// `[{"count": n, "sum": {"views": …}}]`
pub(crate) async fn aggregate(
    conn: &mut PgConnection,
    c: &Collection,
    cond: Condition,
    aggs: &[(String, String)],
) -> ApiResult<Value> {
    let mut sel = Sq::select()
        .from_as(table(&c.collection), Alias::new("t0"))
        .cond_where(cond)
        .to_owned();
    for (func, field) in aggs {
        sel.expr(expression(c, func, field)?);
    }
    let (sql, values) = sel.build_sqlx(PostgresQueryBuilder);
    let row = sqlx::query_with(AssertSqlSafe(sql), values)
        .fetch_one(&mut *conn)
        .await
        .map_err(|e| db_err(e, false))?;
    let mut out = Map::new();
    for (i, (func, field)) in aggs.iter().enumerate() {
        let v: Value = sqlx::Row::try_get::<Option<Value>, _>(&row, i)
            .map_err(|e| db_err(e, false))?
            .unwrap_or(Value::Null);
        if field == "*" {
            out.insert("count".into(), v);
        } else if let Some(o) = out
            .entry(func.clone())
            .or_insert_with(|| Value::Object(Map::new()))
            .as_object_mut()
        {
            o.insert(field.clone(), v);
        }
    }
    Ok(json!([out]))
}

// The closest test is `a_sort_by_a_field_with_no_column_is_refused` (`query/no_column_tests.rs`), about
// sorts; no test of this crate made the expression of an aggregate.
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_function_reads_its_field_and_a_missing_field_is_unknown() {
        let c = Collection {
            fields: vec![Field::new("views", FieldType::Integer)],
            ..Default::default()
        };
        let sql = |func: &str, field: &str| {
            let made = expression(&c, func, field)?;
            Ok(Sq::select().expr(made).to_string(PostgresQueryBuilder))
        };
        let count = "SELECT to_jsonb(count(*))";
        assert_eq!(sql("count", "*"), Ok(count.to_string()));
        for (func, called) in [
            ("count", "count("),
            ("countDistinct", "count(DISTINCT "),
            ("sum", "sum("),
            ("avg", "avg("),
            ("min", "min("),
            ("max", "max("),
        ] {
            let expected = format!("SELECT to_jsonb({called}\"t0\".\"views\"))");
            assert_eq!(sql(func, "views"), Ok(expected));
        }
        let unknown = ApiError::invalid_query(items::unknown::aggregate_field("nope"));
        assert_eq!(sql("sum", "nope"), Err(unknown));
        assert!(sql("sum", "*").is_err() && sql("median", "views").is_err());
    }
}
