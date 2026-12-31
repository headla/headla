//! INSERT, UPDATE and DELETE of items from checked column values. Row-level
//! security decides whether the rows may be written (`USING` / `WITH CHECK`).

mod counter;

use super::table;
use crate::error::{db_err, no_such_table};
use crate::query::{key_eq, key_value, tcol, typed_value_of};
use headla_core::*;
use sea_query::{
    Alias, Condition, Expr, LockType, PostgresQueryBuilder, Query as Sq, ReturningClause,
};
use sea_query_sqlx::SqlxBinder;
use sqlx::{AssertSqlSafe, PgConnection, Postgres};

/// The SQL expression for one column value.
fn expr(f: &Field, v: &ColumnValue) -> ApiResult<Expr> {
    Ok(match v {
        ColumnValue::Now => Expr::cust("now()"),
        ColumnValue::CurrentUser => Expr::cust(crate::rls::RECORDED_PERSON),
        ColumnValue::NewUuid => Expr::cust("gen_random_uuid()"),
        // In an UPDATE the columns on the right are the values the row has now: the item becomes `value` only if it is not that yet.
        ColumnValue::NowWhenFirst { field, value } => Expr::cust_with_exprs(
            "CASE WHEN $1 IS NULL AND $2 IS DISTINCT FROM $3 THEN now() ELSE $1 END",
            [
                Expr::col(Alias::new(f.field.as_str())),
                Expr::col(Alias::new(field.as_str())),
                Expr::val(value.as_str()),
            ],
        ),
        ColumnValue::Value(v) => typed_value_of(f, v)
            .map_err(|e| e.or(ApiError::failed_validation))?
            .unwrap_or(Expr::cust("NULL")),
    })
}

/// The key of a returned row as text, read back as a [`Key`] (a number or a UUID).
fn returned_key() -> ReturningClause {
    ReturningClause::Exprs(vec![Expr::cust("CAST(\"id\" AS text)")])
}

/// Read the key a statement returned.
fn key_of_text(text: &str) -> ApiResult<Key> {
    Key::read(text).ok_or_else(|| {
        ApiError::internal("the database returned a key that is not a number, a UUID or a text key")
    })
}

/// INSERT one row; returns the new key. A key given (a number of a number collection, a UUID of a UUID collection) is used as it
/// is; the number sequence is moved to it first, so no other request is given the key while this one is open.
pub async fn insert(
    tx: &mut PgConnection,
    coll: &str,
    row: &Row,
    explicit_id: Option<Key>,
) -> ApiResult<Key> {
    let mut cols: Vec<Alias> = vec![];
    let mut vals: Vec<Expr> = vec![];
    if let Some(id) = explicit_id {
        if id.kind().spec().counter() {
            counter::move_up_to(tx, coll, id).await?;
        }
        cols.push(Alias::new("id"));
        vals.push(key_value(id)?);
    }
    for (f, v) in row {
        cols.push(Alias::new(f.field.as_str()));
        vals.push(expr(f, v)?);
    }
    let mut insert = Sq::insert();
    insert.into_table(table(coll)).returning(returned_key());
    if cols.is_empty() {
        insert.or_default_values();
    } else {
        insert
            .columns(cols)
            .values(vals)
            .map_err(|e| ApiError::internal(e.to_string()))?;
    }
    let (sql, values) = insert.build_sqlx(PostgresQueryBuilder);
    let text = sqlx::query_scalar_with::<Postgres, String, _>(AssertSqlSafe(sql), values)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| db_err(e, true))?;
    key_of_text(&text)
}

/// UPDATE one row; false when no row was changed (missing or hidden by RLS).
pub async fn update(tx: &mut PgConnection, coll: &str, id: Key, row: &Row) -> ApiResult<bool> {
    let mut sets: Vec<(Alias, Expr)> = vec![];
    for (f, v) in row {
        sets.push((Alias::new(f.field.as_str()), expr(f, v)?));
    }
    if sets.is_empty() {
        sets.push((Alias::new("id"), Expr::col(Alias::new("id"))));
    }
    let (sql, values) = Sq::update()
        .table(table(coll))
        .values(sets)
        .cond_where(Condition::all().add(key_eq(tcol(coll, "id"), id)?))
        .returning(returned_key())
        .build_sqlx(PostgresQueryBuilder);
    let updated = sqlx::query_scalar_with::<Postgres, String, _>(AssertSqlSafe(sql), values)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| db_err(e, true))?;
    Ok(updated.is_some())
}

/// Lock one row as the caller, as a change of it does: true when the caller may change it (the row policies for UPDATE decide), false when it is
/// not there or hidden. Other writers wait; what is saved about the item ([`keep_there`]) does not.
pub async fn lock(tx: &mut PgConnection, coll: &str, id: Key) -> ApiResult<bool> {
    let cond = Condition::all().add(key_eq(tcol(coll, "id"), id)?);
    let found = find(tx, coll, cond, Some(LockType::NoKeyUpdate)).await;
    found.map_err(|e| db_err(e, true))
}

/// Keep one item there until the transaction ends, for what is written about it: a delete of it waits, an ordinary change does not. One that is
/// not there, or went with its collection, is not found. Runs as the connection user, whom no row policy hides an item from.
pub(super) async fn keep_there(tx: &mut PgConnection, coll: &str, id: Key) -> ApiResult<()> {
    let cond = Condition::all().add(key_eq(tcol(coll, "id"), id)?);
    let there = match find(tx, coll, cond, Some(LockType::KeyShare)).await {
        Err(e) if no_such_table(&e) => false,
        found => found.map_err(|e| db_err(e, true))?,
    };
    if there {
        return Ok(());
    }
    Err(ApiError::not_found("Item not found."))
}

/// Is there a row of `coll` that meets `cond` for the caller (the row policies decide)?
pub async fn row_found(tx: &mut PgConnection, coll: &str, cond: Condition) -> ApiResult<bool> {
    let found = find(tx, coll, cond, None).await;
    found.map_err(|e| db_err(e, true))
}

/// [`row_found`], which locks the row with `lock`.
async fn find(
    tx: &mut PgConnection,
    coll: &str,
    cond: Condition,
    lock: Option<LockType>,
) -> Result<bool, sqlx::Error> {
    let mut sel = Sq::select();
    sel.expr(Expr::cust("1")).from(table(coll)).cond_where(cond);
    if let Some(lock) = lock {
        sel.lock(lock);
    }
    let (sql, values) = sel.build_sqlx(PostgresQueryBuilder);
    let found = sqlx::query_scalar_with::<Postgres, i32, _>(AssertSqlSafe(sql), values)
        .fetch_optional(&mut *tx)
        .await?;
    Ok(found.is_some())
}

/// DELETE one row; false when RLS hid it or it doesn't exist.
pub async fn delete(tx: &mut PgConnection, coll: &str, id: Key) -> ApiResult<bool> {
    let (sql, values) = Sq::delete()
        .from_table(table(coll))
        .cond_where(Condition::all().add(key_eq(tcol(coll, "id"), id)?))
        .returning(returned_key())
        .build_sqlx(PostgresQueryBuilder);
    let deleted = sqlx::query_scalar_with::<Postgres, String, _>(AssertSqlSafe(sql), values)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| db_err(e, true))?;
    Ok(deleted.is_some())
}
