//! Fields: ADD COLUMN (filling existing rows), option changes and DROP COLUMN.

use super::aliases;
use super::columns::{column, insert_field_row, presentation, relation, unique_constraints};
use super::forget;
use crate::query::typed_value_of;
use crate::repositories::shared::rows::RunIn;
use crate::{db_err, ddl, rls, Tx};
use headla_core::*;
use sea_query::{Alias, Expr, PostgresQueryBuilder, Table};
use sea_query_sqlx::SqlxBinder;
use serde_json::json;
use sqlx::AssertSqlSafe;

async fn exec(tx: &mut Tx, statement: String) -> ApiResult<()> {
    ddl::run(tx, statement).await.map_err(|e| db_err(e, true))
}

/// Set the new column in every existing row.
async fn fill(tx: &mut Tx, coll: &str, f: &Field, value: &ColumnValue) -> ApiResult<()> {
    let value = match value {
        ColumnValue::Now => Expr::cust("now()"),
        ColumnValue::NewUuid => Expr::cust("gen_random_uuid()"),
        ColumnValue::CurrentUser => Expr::cust(rls::RECORDED_PERSON),
        // Only a write of an item has it: a new column is filled in with a plain value.
        ColumnValue::NowWhenFirst { .. } => return Ok(()),
        ColumnValue::Value(v) => {
            match typed_value_of(f, v).map_err(|e| e.or(ApiError::invalid_payload))? {
                Some(e) => e,
                None => return Ok(()),
            }
        }
    };
    let (sql, values) = sea_query::Query::update()
        .table(Alias::new(coll))
        .value(Alias::new(f.field.as_str()), value)
        .build_sqlx(PostgresQueryBuilder);
    sqlx::query_with(AssertSqlSafe(sql), values)
        .execute(&mut **tx)
        .await
        .map(|_| ())
        .map_err(|e| db_err(e, true))
}

/// `ALTER TABLE … ADD COLUMN` and the foreign key of a relation: the statements that run, and that the preview shows.
pub(crate) fn add_sql(coll: &str, f: &Field) -> Vec<String> {
    if !f.has_column() {
        return vec![];
    }
    let alter = Table::alter()
        .table(Alias::new(coll))
        .add_column(column(f))
        .to_string(PostgresQueryBuilder);
    let mut out = vec![alter];
    if let Some(fk) = relation(coll, f) {
        out.push(fk.to_string(PostgresQueryBuilder));
    }
    out.extend(super::indexes::field_sql(coll, f));
    out
}

/// `ALTER TABLE … ADD UNIQUE`: what makes a many-to-one a one-to-one. The text that runs, and the preview shows.
pub(crate) fn one_to_one_sql(coll: &str, field: &str) -> Vec<String> {
    vec![ddl::add_unique(coll, field)]
}

/// The many-to-one field becomes a one-to-one: the constraint, and the stored type and flag.
pub(crate) async fn one_to_one(tx: &mut Tx, coll: &str, field: &str) -> ApiResult<()> {
    for statement in one_to_one_sql(coll, field) {
        exec(tx, statement).await?;
    }
    sqlx::query("UPDATE headla_fields SET type = 'o2o', is_unique = true WHERE collection = $1 AND field = $2")
        .bind(coll)
        .bind(field)
        .run_in(tx)
        .await
}

/// The targets that more than one item of `coll` links to through `field`, with the keys of those items. It reads the whole collection,
/// so the conversion itself asks for it in `at_own_pace`; for a preview it has the time limit of the request.
pub(crate) async fn duplicate_links(
    db: &crate::Db,
    coll: &str,
    field: &str,
) -> ApiResult<Vec<(Key, Vec<Key>)>> {
    // The keys are read as text, so a number and a UUID come out the same way (issue #286).
    let sql = format!(
        "SELECT CAST({f} AS text) AS target, array_agg(CAST(id AS text) ORDER BY id) AS items FROM {c} WHERE {f} IS NOT NULL GROUP BY {f} HAVING count(*) > 1 ORDER BY {f}",
        f = ddl::ident(field),
        c = ddl::ident(coll)
    );
    let found = sqlx::query_as::<_, (String, Vec<String>)>(AssertSqlSafe(sql))
        .fetch_all(&db.pool)
        .await;
    let rows = found.map_err(|e| db_err(e, false))?;
    Ok(rows
        .into_iter()
        .filter_map(|(target, items)| {
            let target = Key::read(&target)?;
            let items = items.iter().filter_map(|i| Key::read(i)).collect();
            Some((target, items))
        })
        .collect())
}

/// ALTER TABLE … ADD COLUMN, fill existing rows, describe the field.
pub(crate) async fn add(
    tx: &mut Tx,
    coll: &str,
    f: &Field,
    filler: Option<&ColumnValue>,
    sort: i32,
) -> ApiResult<()> {
    for statement in add_sql(coll, f) {
        exec(tx, statement).await?;
    }
    if let Some(v) = filler {
        fill(tx, coll, f, v).await?;
    }
    insert_field_row(tx, coll, f, sort).await
}

/// Put the fields in this order (their `sort`), in the caller's transaction.
pub(crate) async fn reorder(tx: &mut Tx, coll: &str, order: &[String]) -> ApiResult<()> {
    for (i, field) in order.iter().enumerate() {
        sqlx::query("UPDATE headla_fields SET sort = $3 WHERE collection = $1 AND field = $2")
            .bind(coll)
            .bind(field)
            .bind(i as i32)
            .run_in(tx)
            .await?;
    }
    Ok(())
}

/// Store a field's new options; add or drop its unique constraint when that changed.
pub(crate) async fn update(tx: &mut Tx, coll: &str, old: &Field, f: &Field) -> ApiResult<()> {
    if f.unique && !old.unique {
        exec(tx, ddl::add_unique(coll, &f.field)).await?;
    } else if !f.unique && old.unique {
        for constraint in unique_constraints(tx, coll, &f.field).await? {
            exec(tx, ddl::drop_constraint(coll, &constraint)).await?;
        }
    }
    if f.index != old.index {
        super::indexes::set_field(tx, coll, &f.field, f.index).await?;
    }
    if f.full_text != old.full_text {
        super::full_text::set_field(tx, coll, &f.field, f.full_text)
            .await
            .map_err(|e| db_err(e, true))?;
    }
    let q = sqlx::query(
        "UPDATE headla_fields SET required = $3, readonly = $4, hidden = $5, is_unique = $6,
                help_text = $7, choices = $8, default_value = $9,
                control = $10, control_options = $11, format = $12, format_options = $13, label = $14, searchable = $15, place = $16,
                width = $17, section = $18, collapsible = $19, formula = $20, rules = $21, full_text = $22
         WHERE collection = $1 AND field = $2",
    )
    .bind(coll)
    .bind(&f.field)
    .bind(f.required)
    .bind(f.readonly)
    .bind(f.hidden)
    .bind(f.unique)
    .bind(&f.help_text)
    .bind(json!(f.choices))
    .bind(if f.default_value.is_null() {
        None
    } else {
        Some(f.default_value.clone())
    });
    presentation(q, f).bind(f.full_text).run_in(tx).await
}

/// ALTER TABLE … DROP COLUMN. Generated policies may mention the column, so they
/// are dropped first; the service rebuilds them afterwards.
pub(crate) async fn delete(tx: &mut Tx, coll: &str, field: &str) -> ApiResult<()> {
    rls::drop_policies(tx).await?;
    aliases::drop_depending_on(tx, coll, Some(field)).await?;
    super::indexes::forget_field(tx, coll, field).await?;
    let columns: Option<bool> = sqlx::query_scalar(
        "SELECT NOT EXISTS (SELECT 1 FROM headla_relations r
                          WHERE r.from_collection = $1 AND r.from_field = $2 AND r.related_field IS NOT NULL)",
    )
    .bind(coll)
    .bind(field)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| db_err(e, true))?;
    if columns.unwrap_or(true) {
        let drop = Table::alter()
            .table(Alias::new(coll))
            .drop_column(Alias::new(field))
            .to_string(PostgresQueryBuilder);
        exec(tx, drop).await?;
    }
    for sql in [
        "DELETE FROM headla_fields WHERE collection = $1 AND field = $2",
        "UPDATE headla_collections SET title_field = NULL WHERE collection = $1 AND title_field = $2",
    ] {
        sqlx::query(sql)
            .bind(coll)
            .bind(field)
            .run_in(tx)
            .await?;
    }
    forget::field(tx, coll, field).await
}
