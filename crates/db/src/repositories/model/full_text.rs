//! The GIN index on the words of a long text whose `full_text` switch is on (issues #29, #293): made when such a field is made or switched
//! on, dropped when it is switched off, made again for every such long text of a
//! collection whose search language changes ([`rebuild`], issue #293), and after every start for each long text field that has none in
//! its language yet, so a project made before full-text search gets them without a change to a migration it already ran.
//! The index is on the same expression the search uses (`crate::query::full_text::vector`: the first `WORDS_FROM` letters, so no value is
//! too long for it), in the search language of the collection (`headla_collections.search_language`, read by the statement itself, so
//! the index and the stored language never disagree). PostgreSQL quotes the names (`format` with `%I` and `%L`). The indexes of older fields are built by a job after the start ([`index_missing`]), each with
//! `CREATE INDEX CONCURRENTLY`, so writes to a large table go on while it is built and the start never waits for it or fails with it.

use crate::query::full_text::WORDS_FROM;
use sqlx::{Connection, PgConnection, PgPool};

/// The `CREATE INDEX` statement of the full-text index of `col` in table `tbl`, in the search language of the collection, under a new name
/// `headla_fts_<12 hex>`; `$3` is `CONCURRENTLY ` or nothing (a constant of this file, never a value of a request).
const STATEMENT: &str = "SELECT format('CREATE INDEX %s%I ON %I USING gin (to_tsvector(%L::regconfig, left(%I, %s)))', $3::text, \
     'headla_fts_' || substr(md5(random()::text || clock_timestamp()::text), 1, 12), $1::text, \
     COALESCE((SELECT search_language FROM headla_collections WHERE collection = $1), 'simple'), $2::text, $4::int)";

/// The fields of the types in `$1` (those whose words are searched, [`full_text_types`]) whose column has no usable full-text index in the
/// search language of its collection yet (a field whose table or column is missing is left out). It reads the catalog of this schema only, and the definition of an index only once the index
/// is known to be one of ours (`CASE`): a view such as `pg_indexes` reads the tables of every schema, and a test dropping its own schema at the
/// same moment made it fail with "could not open relation with OID". An index a stopped build left unusable (`indisvalid` false) is no index.
const MISSING: &str = "WITH here AS (SELECT oid FROM pg_namespace WHERE nspname = current_schema()) \
     SELECT f.collection, f.field FROM headla_fields f JOIN headla_collections c ON c.collection = f.collection \
     WHERE f.type = ANY($1::text[]) AND f.full_text \
       AND EXISTS (SELECT 1 FROM pg_class t JOIN pg_attribute a ON a.attrelid = t.oid \
                   WHERE t.relnamespace = (SELECT oid FROM here) AND t.relname = f.collection \
                     AND a.attname = f.field AND a.attnum > 0 AND NOT a.attisdropped) \
       AND NOT EXISTS (SELECT 1 FROM pg_class t JOIN pg_index x ON x.indrelid = t.oid JOIN pg_class i ON i.oid = x.indexrelid \
                   WHERE t.relnamespace = (SELECT oid FROM here) AND t.relname = f.collection AND x.indisvalid \
                     AND CASE WHEN t.relnamespace = (SELECT oid FROM here) AND i.relname LIKE 'headla\\_fts\\_%' \
                         THEN position(format('to_tsvector(%L::regconfig, \"left\"(%s, %s))', c.search_language, quote_ident(f.field), $2::int) \
                              IN pg_get_indexdef(i.oid)) > 0 \
                         ELSE false END) \
     ORDER BY f.collection, f.field";

/// The statements that drop the full-text indexes of this schema that a stopped build left unusable.
const UNUSABLE: &str =
    "SELECT format('DROP INDEX CONCURRENTLY IF EXISTS %I', i.relname) FROM pg_index x \
     JOIN pg_class i ON i.oid = x.indexrelid \
     WHERE i.relnamespace = (SELECT oid FROM pg_namespace WHERE nspname = current_schema()) \
       AND i.relname LIKE 'headla\\_fts\\_%' AND NOT x.indisvalid";

/// Only one job of a project builds at a time (two servers starting together): a session lock, let go when the job's connection closes.
const ONE_JOB: &str = "SELECT pg_try_advisory_lock(hashtext('headla_fts:' || current_schema()))";

/// Make the full-text index of the long text `col` of table `tbl` (`how` is `CONCURRENTLY ` or nothing).
async fn create(
    conn: &mut PgConnection,
    tbl: &str,
    col: &str,
    how: &str,
) -> Result<(), sqlx::Error> {
    let create: String = sqlx::query_scalar(STATEMENT)
        .bind(tbl)
        .bind(col)
        .bind(how)
        .bind(WORDS_FROM)
        .fetch_one(&mut *conn)
        .await?;
    sqlx::query(sqlx::AssertSqlSafe(create))
        .execute(&mut *conn)
        .await?;
    Ok(())
}

/// Make the full-text index of the long text `col` of table `tbl`, in the transaction that makes the field.
pub(crate) async fn index(
    conn: &mut PgConnection,
    tbl: &str,
    col: &str,
) -> Result<(), sqlx::Error> {
    create(conn, tbl, col, "").await
}

/// The statements that drop every full-text index of table `$1` in this schema. `::name` cuts a key that is longer than
/// PostgreSQL keeps, as it cut the name of the table (issue #1925).
const OF_TABLE: &str = "SELECT format('DROP INDEX %I', i.relname) FROM pg_index x \
     JOIN pg_class i ON i.oid = x.indexrelid JOIN pg_class t ON t.oid = x.indrelid \
     WHERE t.relnamespace = (SELECT oid FROM pg_namespace WHERE nspname = current_schema()) \
       AND t.relname = $1::name AND i.relname LIKE 'headla\\_fts\\_%'";

/// The statements that drop the full-text indexes of column `$2` of table `$1` in this schema: those whose expression reads the column. As
/// in [`MISSING`], the definition of an index is asked for only inside a `CASE` once the index is known to be one of ours (issue #1263): the
/// order of conditions joined with `AND` is PostgreSQL's, and it could open an index of another schema that is dropped at that moment.
const OF_COLUMN: &str = "SELECT format('DROP INDEX %I', i.relname) FROM pg_index x \
     JOIN pg_class i ON i.oid = x.indexrelid JOIN pg_class t ON t.oid = x.indrelid \
     WHERE t.relnamespace = (SELECT oid FROM pg_namespace WHERE nspname = current_schema()) \
       AND t.relname = $1::name AND i.relname LIKE 'headla\\_fts\\_%' \
       AND CASE WHEN t.relnamespace = (SELECT oid FROM pg_namespace WHERE nspname = current_schema()) \
                 AND t.relname = $1::name AND i.relname LIKE 'headla\\_fts\\_%' \
           THEN position(format('\"left\"(%s, ', quote_ident($2::name)) IN pg_get_indexdef(i.oid)) > 0 \
           ELSE false END";

/// Run each statement `list` (a query of this file bound to `tbl` and, when given, `col`) answers.
async fn drop_all(
    conn: &mut PgConnection,
    list: &'static str,
    tbl: &str,
    col: Option<&str>,
) -> Result<(), sqlx::Error> {
    let mut q = sqlx::query_scalar(list).bind(tbl);
    if let Some(col) = col {
        q = q.bind(col);
    }
    let drops: Vec<String> = q.fetch_all(&mut *conn).await?;
    for drop in drops {
        sqlx::query(sqlx::AssertSqlSafe(drop))
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

/// The `full_text` switch of the long text `col` of table `tbl` changed (issue #293): make its index when it is on, drop it when it is off,
/// in the transaction that saves the field.
pub(crate) async fn set_field(
    conn: &mut PgConnection,
    tbl: &str,
    col: &str,
    on: bool,
) -> Result<(), sqlx::Error> {
    if on {
        create(conn, tbl, col, "").await
    } else {
        drop_all(conn, OF_COLUMN, tbl, Some(col)).await
    }
}

/// Is `lang` a text search configuration this database has and the search finds by its name (`pg_ts_config`, issue #293)?
pub(crate) async fn known(conn: &mut PgConnection, lang: &str) -> Result<bool, sqlx::Error> {
    sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM pg_ts_config WHERE cfgname = $1 AND pg_ts_config_is_visible(oid))",
    )
    .bind(lang)
    .fetch_one(conn)
    .await
}

/// Make the full-text indexes of table `tbl` again, in the search language its collection has now (issue #293), in the transaction that
/// changes the language: the old ones are dropped, so the table is written to only after the commit.
pub(crate) async fn rebuild(conn: &mut PgConnection, tbl: &str) -> Result<(), sqlx::Error> {
    drop_all(conn, OF_TABLE, tbl, None).await?;
    let fields: Vec<String> = sqlx::query_scalar(
        "SELECT field FROM headla_fields WHERE collection = $1 AND type = ANY($2::text[]) AND full_text ORDER BY field",
    )
    .bind(tbl)
    .bind(full_text_types())
    .fetch_all(&mut *conn)
    .await?;
    for col in fields {
        create(conn, tbl, &col, "").await?;
    }
    Ok(())
}

/// The stored names of the types whose words are searched through a full-text index (`TypeSql::full_text`), as the registry gives them: the
/// same rule as the making of a field ([`super::columns`]).
fn full_text_types() -> Vec<&'static str> {
    crate::query::types::shared()
        .all()
        .iter()
        .filter(|t| t.full_text())
        .map(|t| t.id())
        .collect()
}

/// The job after a start: give every field of such a type without a usable full-text index one; the number of indexes made. A field whose
/// index fails is logged and left for the next start; the others are still built.
pub(crate) async fn index_missing(pool: &PgPool) -> usize {
    build_missing(pool).await.unwrap_or_else(|e| {
        tracing::warn!(error = %e, "could not index the long texts by their words");
        0
    })
}

/// [`index_missing`] on a connection of its own, which holds [`ONE_JOB`] until it closes; the number of indexes made.
async fn build_missing(pool: &PgPool) -> Result<usize, sqlx::Error> {
    let mut conn = pool.acquire().await?.detach();
    let mine: bool = sqlx::query_scalar(ONE_JOB).fetch_one(&mut conn).await?;
    if !mine {
        return Ok(0);
    }
    let unusable: Vec<String> = sqlx::query_scalar(UNUSABLE).fetch_all(&mut conn).await?;
    for drop in unusable {
        if let Err(e) = sqlx::query(sqlx::AssertSqlSafe(drop))
            .execute(&mut conn)
            .await
        {
            tracing::warn!(error = %e, "could not drop an unusable index of the words of a long text");
        }
    }
    let missing: Vec<(String, String)> = sqlx::query_as(MISSING)
        .bind(full_text_types())
        .bind(WORDS_FROM)
        .fetch_all(&mut conn)
        .await?;
    let mut made = 0;
    for (tbl, col) in missing {
        match create(&mut conn, &tbl, &col, "CONCURRENTLY ").await {
            Ok(()) => made += 1,
            Err(e) => {
                tracing::warn!(collection = %tbl, field = %col, error = %e, "could not index a long text by its words")
            }
        }
    }
    conn.close().await?;
    Ok(made)
}

#[cfg(test)]
mod tests {
    use super::*;

    // Closest test: `a_long_text_field_gets_its_full_text_index_when_it_is_made_and_a_short_one_does_not` in `services/tests/indexes.rs`, which
    // makes a field; this is the start's look-up of older fields, which takes its types from the same registry (issue #29 review).
    #[test]
    fn the_start_indexes_the_types_the_registry_searches_by_their_words() {
        assert_eq!(full_text_types(), ["text"]);
        // The types the switch may be on for (issue #293) are the ones indexed here, and only a field with it on is indexed.
        let allowed = |t: &&str| headla_core::FieldType::from_api(t).is_some_and(|k| k.by_words());
        assert!(full_text_types().iter().all(allowed));
        assert!(MISSING.contains("AND f.full_text"));
        assert!(
            !MISSING.contains("'text'"),
            "the types are bound, not written in the query"
        );
    }
}
