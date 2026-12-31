//! Indexes (issue #222): `CREATE INDEX` and `DROP INDEX` with the row of `headla_indexes` that records each, in the caller's transaction.
//! A field's own index (`Field::index`) is a row with one field; an index on several fields is a row with several. The text of a
//! statement is made here once, for the preview and for the run.

use crate::repositories::shared::rows::RunIn;
use crate::{db_err, ddl, Tx};
use headla_core::model::index::index_name;
use headla_core::{ApiResult, Collection, Field, Index};
use sqlx::query;

async fn exec(tx: &mut Tx, statement: String) -> ApiResult<()> {
    ddl::run(tx, statement).await.map_err(|e| db_err(e, true))
}

/// `CREATE INDEX` on `fields` of `table`, named `name`.
pub fn create_sql(table: &str, name: &str, fields: &[String]) -> String {
    ddl::create_index(name, table, fields)
}

/// `CREATE INDEX` (or `CREATE UNIQUE INDEX`) for an index of several fields of `table`.
pub fn index_sql(table: &str, index: &Index) -> String {
    ddl::create_index_of(&index.name, table, &index.fields, index.unique)
}

/// The statement that makes the index of one field, when it asks for one and has a column.
pub(crate) fn field_sql(table: &str, f: &Field) -> Option<String> {
    let fields = [f.field.clone()];
    (f.index && f.has_column()).then(|| create_sql(table, &index_name(table, &fields), &fields))
}

/// The statements that make the indexes of a new collection: its fields' and its indexes on several fields.
pub(crate) fn collection_sql(c: &Collection) -> Vec<String> {
    c.fields
        .iter()
        .filter_map(|f| field_sql(&c.collection, f))
        .chain(c.indexes.iter().map(|i| index_sql(&c.collection, i)))
        .collect()
}

/// Record an index (the statement that makes it is run by the caller).
pub(crate) async fn record(
    tx: &mut Tx,
    coll: &str,
    name: &str,
    fields: &[String],
    unique: bool,
) -> ApiResult<()> {
    query(
        "INSERT INTO headla_indexes (collection, name, fields, is_unique) VALUES ($1, $2, $3, $4)",
    )
    .bind(coll)
    .bind(name)
    .bind(fields)
    .bind(unique)
    .run_in(tx)
    .await
}

/// Make an index on several fields (unique when it asks to be) and record it.
pub(crate) async fn add(tx: &mut Tx, coll: &str, index: &Index) -> ApiResult<()> {
    exec(tx, index_sql(coll, index)).await?;
    record(tx, coll, &index.name, &index.fields, index.unique).await
}

/// Forget the rows a statement deletes (it returns their names, and the arguments are the collection and a list) and drop those indexes.
async fn drop_where(tx: &mut Tx, sql: &'static str, args: (&str, &[String])) -> ApiResult<()> {
    let names: Vec<String> = query_scalar(tx, sql, args).await?;
    for name in names {
        exec(tx, ddl::drop_index(&name)).await?;
    }
    Ok(())
}

async fn query_scalar(
    tx: &mut Tx,
    sql: &'static str,
    (coll, arg): (&str, &[String]),
) -> ApiResult<Vec<String>> {
    sqlx::query_scalar(sql)
        .bind(coll)
        .bind(arg)
        .fetch_all(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))
}

/// Drop the index called `name` of `coll` and forget it.
pub(crate) async fn remove(tx: &mut Tx, coll: &str, name: &str) -> ApiResult<()> {
    let names = [name.to_string()];
    drop_where(
        tx,
        "DELETE FROM headla_indexes WHERE collection = $1 AND name = ANY($2) RETURNING name",
        (coll, &names),
    )
    .await
}

/// Make or drop the index of one field (its `index` option changed).
pub(crate) async fn set_field(tx: &mut Tx, coll: &str, field: &str, on: bool) -> ApiResult<()> {
    let fields = [field.to_string()];
    if on {
        let name = index_name(coll, &fields);
        exec(tx, create_sql(coll, &name, &fields)).await?;
        return record(tx, coll, &name, &fields, false).await;
    }
    drop_where(
        tx,
        "DELETE FROM headla_indexes WHERE collection = $1 AND fields = $2 RETURNING name",
        (coll, &fields),
    )
    .await
}

/// A column is dropped: PostgreSQL drops every index that covers it, and the rows that record them go.
pub(crate) async fn forget_field(tx: &mut Tx, coll: &str, field: &str) -> ApiResult<()> {
    query("DELETE FROM headla_indexes WHERE collection = $1 AND $2 = ANY(fields)")
        .bind(coll)
        .bind(field)
        .run_in(tx)
        .await
}

/// A column is renamed: the rows follow it (PostgreSQL's indexes already do), and so do the names of the indexes ([`super::index_names`]).
pub(crate) async fn rename_field(
    tx: &mut Tx,
    coll: &str,
    (old, new): (&str, &str),
) -> ApiResult<()> {
    query("UPDATE headla_indexes SET fields = array_replace(fields, $2, $3) WHERE collection = $1")
        .bind(coll)
        .bind(old)
        .bind(new)
        .run_in(tx)
        .await?;
    super::index_names::name_again(tx).await.map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use headla_core::FieldType;

    #[test]
    fn the_statement_names_the_table_the_index_and_the_columns_in_order() {
        let fields = ["status".to_string(), "views".to_string()];
        assert_eq!(
            create_sql("posts", "posts_status_views_1", &fields),
            "CREATE INDEX \"posts_status_views_1\" ON \"posts\" (\"status\" NULLS FIRST, \"views\" NULLS FIRST)"
        );
    }

    #[test]
    fn a_field_has_a_statement_only_when_it_asks_for_an_index_and_has_a_column() {
        let mut views = Field::new("views", FieldType::Integer);
        assert_eq!(field_sql("posts", &views), None);
        views.index = true;
        let sql = field_sql("posts", &views).unwrap_or_default();
        assert!(
            sql.starts_with("CREATE INDEX \"posts_views_")
                && sql.ends_with("ON \"posts\" (\"views\" NULLS FIRST)"),
            "{sql}"
        );
        let mut tags = Field::new("tags", FieldType::M2m);
        tags.index = true;
        assert_eq!(field_sql("posts", &tags), None, "no column");
    }

    #[test]
    fn a_new_collection_makes_the_indexes_of_its_fields_in_order() {
        let mut a = Field::new("a", FieldType::String);
        let b = Field::new("b", FieldType::String);
        let mut c = Field::new("c", FieldType::Integer);
        a.index = true;
        c.index = true;
        let coll = Collection {
            collection: "t".into(),
            fields: vec![Field::primary_key(), a, b, c],
            ..Default::default()
        };
        let all = collection_sql(&coll);
        assert_eq!(all.len(), 2);
        assert!(all[0].contains("(\"a\" NULLS FIRST)") && all[1].contains("(\"c\" NULLS FIRST)"));
    }
}
