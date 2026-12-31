//! Collections: CREATE TABLE, its system rows, and DROP TABLE.

use super::aliases;
use super::columns::{column, insert_field_row, primary_key, relation};
use super::forget;
use super::full_text;
use crate::repositories::items::revision_write::triggers_sql;
use crate::{db_err, ddl, rls, Tx};
use headla_core::*;
use sea_query::{Alias, PostgresQueryBuilder, Table};

async fn exec(tx: &mut Tx, statement: String) -> ApiResult<()> {
    ddl::run(tx, statement).await.map_err(|e| db_err(e, true))
}

/// The search language of `c` (issue #293), refused under `search_language` when PostgreSQL has no such text search configuration.
async fn language<'c>(tx: &mut Tx, c: &'c Collection) -> ApiResult<&'c str> {
    let lang = c.language();
    if full_text::known(tx, lang)
        .await
        .map_err(|e| db_err(e, true))?
    {
        Ok(lang)
    } else {
        Err(ApiError::field(
            "search_language",
            format!("This database has no search language \"{lang}\"."),
        ))
    }
}

/// `CREATE TABLE` with `id bigserial PRIMARY KEY` plus the fields and their foreign keys: the text that runs, and that the
/// preview shows.
pub(crate) fn create_sql(c: &Collection) -> String {
    let name = c.collection.as_str();
    let mut create = Table::create();
    create
        .table(Alias::new(name))
        .col(primary_key(c.id_spec().key_kind()));
    for f in c.fields.iter().filter(|f| !f.is_pk() && f.has_column()) {
        create.col(column(f));
        if let Some(mut fk) = relation(name, f) {
            create.foreign_key(&mut fk);
        }
    }
    create.to_string(PostgresQueryBuilder)
}

/// CREATE TABLE with `id bigserial PRIMARY KEY` plus the fields, describe it in the system tables, have it forget what is kept of an item
/// that goes, and secure it with row-level security.
pub(crate) async fn create(tx: &mut Tx, c: &Collection) -> ApiResult<()> {
    let name = c.collection.as_str();
    let lang = language(tx, c).await?;
    exec(tx, create_sql(c)).await?;
    for statement in super::indexes::collection_sql(c) {
        exec(tx, statement).await?;
    }
    // A collection that names no place comes after the others; one read back from a model export keeps its place, folder, names
    // and title field (issue #459), unless another collection has that place: then it comes after the others too, so no two
    // collections share a place and the order of the list stays defined.
    sqlx::query(
        "INSERT INTO headla_collections (collection, icon, color, description, is_single, label, sort, id_type,
                                         title_field, group_name, singular_name, plural_name, search_language)
         VALUES ($1, $2, $3, $4, $5, $6,
                 CASE WHEN $8 > 0 AND NOT EXISTS (SELECT 1 FROM headla_collections WHERE sort = $8) THEN $8
                      ELSE (SELECT COALESCE(max(sort), 0) + 1 FROM headla_collections) END,
                 $7, $9, $10, $11, $12, $13)",
    )
    .bind(name)
    .bind(&c.icon)
    .bind(&c.color)
    .bind(&c.description)
    .bind(c.is_single)
    .bind(&c.label)
    .bind(&c.id_type)
    .bind(c.sort)
    .bind(&c.title_field)
    .bind(&c.group)
    .bind(&c.singular)
    .bind(&c.plural)
    .bind(lang)
    .execute(&mut **tx)
    .await
    .map_err(|e| db_err(e, true))?;
    for (i, f) in c.fields.iter().enumerate() {
        insert_field_row(tx, name, f, i as i32).await?;
    }
    // After the collection's own row: a row of `headla_indexes` refers to it.
    for index in &c.indexes {
        super::indexes::record(tx, name, &index.name, &index.fields, index.unique).await?;
    }
    for statement in triggers_sql(name) {
        exec(tx, statement).await?;
    }
    rls::secure_table(tx, name).await
}

/// Icon, colour, description, single-item flag, title field, label, folder, place in the sidebar, the names of one item and of
/// several, the ID type of new items and the search language; a new search language makes the full-text indexes again (issue #293).
pub(crate) async fn update(tx: &mut Tx, c: &Collection) -> ApiResult<()> {
    let lang = language(tx, c).await?;
    let was: Option<String> = sqlx::query_scalar(
        "SELECT search_language FROM headla_collections WHERE collection = $1 FOR UPDATE",
    )
    .bind(&c.collection)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| db_err(e, true))?;
    sqlx::query("UPDATE headla_collections SET icon = $2, color = $3, description = $4, is_single = $5, title_field = $6, label = $7, group_name = $8, sort = $9, singular_name = $10, plural_name = $11, id_type = $12, search_language = $13 WHERE collection = $1")
        .bind(&c.collection)
        .bind(&c.icon)
        .bind(&c.color)
        .bind(&c.description)
        .bind(c.is_single)
        .bind(&c.title_field)
        .bind(&c.label)
        .bind(&c.group)
        .bind(c.sort)
        .bind(&c.singular)
        .bind(&c.plural)
        .bind(&c.id_type)
        .bind(lang)
        .execute(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))?;
    if was.is_some_and(|w| w != lang) {
        full_text::rebuild(tx, &c.collection)
            .await
            .map_err(|e| db_err(e, true))?;
    }
    Ok(())
}

/// The place in the sidebar and the folder of each collection given, in the caller's transaction.
pub(crate) async fn place(tx: &mut Tx, changed: &[Collection]) -> ApiResult<()> {
    for c in changed {
        sqlx::query(
            "UPDATE headla_collections SET group_name = $2, sort = $3 WHERE collection = $1",
        )
        .bind(&c.collection)
        .bind(&c.group)
        .bind(c.sort)
        .execute(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))?;
    }
    Ok(())
}

/// DROP TABLE … CASCADE, and the grants on it. Relation fields elsewhere that pointed here become plain numbers.
pub(crate) async fn delete(tx: &mut Tx, name: &str) -> ApiResult<()> {
    let drop = Table::drop()
        .table(Alias::new(name))
        .if_exists()
        .cascade()
        .to_string(PostgresQueryBuilder);
    exec(tx, drop).await?;
    aliases::drop_depending_on(tx, name, None).await?;
    for sql in [
        "UPDATE headla_fields f SET type = 'integer' FROM headla_relations r
         WHERE r.from_collection = f.collection AND r.from_field = f.field AND r.to_collection = $1",
        "DELETE FROM headla_relations WHERE to_collection = $1",
        "DELETE FROM headla_collections WHERE collection = $1",
    ] {
        sqlx::query(sql)
            .bind(name)
            .execute(&mut **tx)
            .await
            .map_err(|e| db_err(e, true))?;
    }
    forget::collection(tx, name).await
}
