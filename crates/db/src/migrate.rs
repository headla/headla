//! Run the embedded migrations (`migrations/0001_initial.sql`).

use crate::error::sql;
use crate::{rls, DbError};
use sqlx::migrate::MigrateError;
use sqlx::PgPool;

/// PostgreSQL's code for a statement that the user has no right to (`insufficient_privilege`).
const NO_RIGHT: &str = "42501";

/// Whether the text of a migration failed because the user lacks a right.
fn lacks_a_right(e: &MigrateError) -> bool {
    let MigrateError::ExecuteMigration(e, _) = e else {
        return false;
    };
    e.as_database_error()
        .is_some_and(|d| d.code().as_deref() == Some(NO_RIGHT))
}

/// The migrations give functions to the role that removes old entries. When the user may not use that role, the error names the statement
/// that is missing (issue #1455).
pub(crate) async fn run(pool: &PgPool) -> Result<(), DbError> {
    let Err(failed) = sqlx::migrate!("../../migrations").run(pool).await else {
        return Ok(());
    };
    if lacks_a_right(&failed) {
        let mut conn = pool.acquire().await.map_err(sql("no connection"))?;
        if let Some(refused) = rls::refusal(&mut conn, rls::RETENTION_ROLE).await? {
            // Another right can be missing beside the role: the answer does not name it, so the log does (issue #1800).
            tracing::warn!(error = %failed, "a migration failed because the database user lacks a right");
            return Err(refused);
        }
    }
    Err(failed.into())
}
