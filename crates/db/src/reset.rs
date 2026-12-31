//! The databases a development or test run makes: `headla db reset` drops and recreates one, and a shard of the self-test
//! asks for one of its own ([`ensure_database`], issue #1062).

use crate::error::sql;
use crate::pool::redact;
use crate::{ddl, shared, Db, DbConfig, DbError};
use sqlx::Connection;
use std::time::Duration;

/// A connection to the server's `postgres` database, and the name of the database in `database_url`: only a plain name, and
/// never a maintenance database.
async fn maintenance(
    database_url: &str,
    ca_file: Option<&str>,
) -> Result<(sqlx::PgConnection, String), DbError> {
    let opts = crate::connect_options(database_url, ca_file)?;
    let name = opts.get_database().unwrap_or_default().to_string();
    if name.is_empty()
        || matches!(name.as_str(), "postgres" | "template0" | "template1")
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
    {
        return Err(DbError::BadDatabase(name));
    }
    let admin = opts.database("postgres");
    let conn = tokio::time::timeout(
        Duration::from_secs(5),
        sqlx::PgConnection::connect_with(&admin),
    )
    .await
    .map_err(|_| DbError::Timeout)?
    .map_err(|source| DbError::Connect {
        url: redact(database_url),
        source,
    })?;
    Ok((conn, name))
}

/// Drop the database named in `database_url` and create it again, empty. Returns the name.
pub async fn reset_database(database_url: &str, ca_file: Option<&str>) -> Result<String, DbError> {
    let (mut conn, name) = maintenance(database_url, ca_file).await?;
    ddl::run(&mut conn, ddl::drop_database(&name))
        .await
        .map_err(sql("could not drop the database"))?;
    ddl::run(&mut conn, ddl::create_database(&name))
        .await
        .map_err(sql("could not create the database"))?;
    let _ = conn.close().await;
    Ok(name)
}

/// [`reset_database`] for the project of `cfg`, whose tables are made again too. It stays the same project: it keeps its id, so its files stay
/// its own (issue #1863). When the id cannot be read, nothing is dropped: without it the next start would be refused on the project's own files.
pub async fn reset_project(cfg: &DbConfig) -> Result<String, DbError> {
    // The name is checked before anything else is asked of the database.
    let (conn, _) = maintenance(&cfg.database_url, cfg.ca_file.as_deref()).await?;
    let _ = conn.close().await;
    let id = tokio::time::timeout(Duration::from_secs(5), project_id(cfg))
        .await
        .map_err(|_| DbError::Timeout)??;
    let name = reset_database(&cfg.database_url, cfg.ca_file.as_deref()).await?;
    let Some(id) = id else { return Ok(name) };
    let (db, _, guard) = Db::connect(cfg).await?;
    let kept = sqlx::query("UPDATE headla_settings SET project_id = $1::uuid WHERE id = 1")
        .bind(id)
        .execute(&db.pool)
        .await
        .map_err(sql("could not keep the id of the project"));
    guard.release().await;
    db.pool.close().await;
    kept.map(|_| name)
}

/// The id of the project of `cfg`; None when there is no such database, or no project with an id in it. Any other failure is an error.
async fn project_id(cfg: &DbConfig) -> Result<Option<String>, DbError> {
    let base = crate::connect_options(&cfg.database_url, cfg.ca_file.as_deref())?;
    let options = crate::pool::in_schema(cfg, base)?;
    let mut conn = match sqlx::PgConnection::connect_with(&options).await {
        Err(e) if says(&e, &[NO_DATABASE]) => return Ok(None),
        other => other.map_err(crate::pool::connect_error(&cfg.database_url))?,
    };
    let id = sqlx::query_scalar("SELECT project_id::text FROM headla_settings WHERE id = 1");
    let id = id.fetch_optional(&mut conn).await;
    let _ = conn.close().await;
    match id {
        Err(e) if says(&e, &[NO_TABLE, NO_COLUMN]) => Ok(None),
        other => other.map_err(sql(
            "could not read the id of the project, so nothing was dropped",
        )),
    }
}

/// `invalid_catalog_name`, `undefined_table` and `undefined_column` of PostgreSQL.
const NO_DATABASE: &str = "3D000";
const NO_TABLE: &str = "42P01";
const NO_COLUMN: &str = "42703";

/// Whether PostgreSQL answered with one of the SQLSTATE `codes`.
fn says(e: &sqlx::Error, codes: &[&str]) -> bool {
    let code = e.as_database_error().and_then(|d| d.code());
    code.is_some_and(|c| codes.contains(&c.as_ref()))
}

/// Create the database named in `database_url` when it is not there yet; true when this call made it. A database that is there
/// is left as it is.
pub async fn ensure_database(database_url: &str, ca_file: Option<&str>) -> Result<bool, DbError> {
    let (mut conn, name) = maintenance(database_url, ca_file).await?;
    let made = shared::DATABASE
        .ensure(&mut conn, &name, ddl::create_database(&name))
        .await?;
    let _ = conn.close().await;
    Ok(made)
}
