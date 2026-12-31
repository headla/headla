//! What PostgreSQL says about each variable and type of column, against what the filters take (issue #1288).

use super::common::schema_name;
use super::{filtered, ids, COLUMNS};
use headla_db::Db;
use serde_json::json;
use sqlx::PgPool;

/// Each place where a filter is taken, or refused, otherwise than the database casts: one line each, empty when they agree. It reports
/// instead of asserting, so the caller drops its schema first and a failed run leaves none behind (issue #1265).
pub async fn differences(db: &Db) -> Vec<String> {
    let mut wrong = Vec::new();
    for id in ["auth.uid", "auth.role", "now", "today"] {
        let function = if id == "today" { "auth.today" } else { id };
        for (field, _, column) in COLUMNS {
            let sql = format!("SELECT CAST({function}() AS {column}) WHERE false");
            let cast = sqlx::query(sqlx::AssertSqlSafe(sql))
                .execute(&db.pool)
                .await;
            let code = cast
                .as_ref()
                .err()
                .and_then(|e| e.as_database_error()?.code().map(|c| c.to_string()));
            if !(cast.is_ok() || code.as_deref() == Some("42846")) {
                wrong.push(format!("{id} {column}: {cast:?}"));
                continue;
            }
            let taken = filtered(&json!({field: {"_in": {"_fn": id}}}));
            if taken.is_ok() != (cast.is_ok() && ids::fits(id, column)) {
                wrong.push(format!("{id} on {field}: {taken:?}"));
            }
        }
    }
    wrong
}

async fn pool() -> PgPool {
    let url = super::common::config("").database_url;
    PgPool::connect(&url)
        .await
        .expect("PostgreSQL (DATABASE_URL)")
}

/// The check in a schema made for this run (`name` tells the tests of one program apart) and dropped before a failure is reported:
/// one that stays is refused once a migration changes (#1265).
pub async fn in_a_schema_of_its_own(name: &str) -> Vec<String> {
    let db = super::common::fresh(name).await;
    let wrong = differences(&db).await;
    db.drop_schema().await;
    wrong
}

/// Writes another checksum for the first migration into the migrations record of the schema `name`, if it is still there.
pub async fn change_first_migration(name: &str) {
    let table = format!("\"{}\"._sqlx_migrations", schema_name(name));
    let pool = pool().await;
    let there: Option<String> = sqlx::query_scalar("SELECT to_regclass($1)::text")
        .bind(&table)
        .fetch_one(&pool)
        .await
        .expect("the migrations record is asked for");
    if there.is_some() {
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "UPDATE {table} SET checksum = '\\x00' WHERE version = 1"
        )))
        .execute(&pool)
        .await
        .expect("the checksum is changed");
    }
    pool.close().await;
}

/// The schemas of the check that are still in the database.
pub async fn schemas_left(name: &str) -> Vec<String> {
    let pool = pool().await;
    let left = sqlx::query_scalar("SELECT nspname::text FROM pg_namespace WHERE nspname = $1")
        .bind(schema_name(name))
        .fetch_all(&pool)
        .await
        .expect("pg_namespace is read");
    pool.close().await;
    left
}
