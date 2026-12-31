//! Whether the connection user may use the roles of Headla. They belong to the whole PostgreSQL server, so the user of another project may
//! have made them, and only a superuser or that user can hand them out (issue #1455).

use super::REQUEST_ROLES;
use crate::error::sql;
use crate::DbError;
use sqlx::PgConnection;

/// The role that owns the functions which remove old entries. The migration makes it.
pub(crate) const RETENTION_ROLE: &str = "headla_retention";

/// The connection user, quoted where SQL needs it, and the roles among `$1` that are there and that this user may not switch to. A
/// membership `WITH SET FALSE` does not count: it allows neither `SET ROLE` nor giving a function to the role (issue #1800).
const NOT_HELD: &str = "SELECT quote_ident(current_user), ARRAY(
    SELECT rolname::text FROM pg_roles
    WHERE rolname = ANY($1) AND NOT pg_has_role(current_user, oid, 'SET') ORDER BY rolname)";

/// The error that stops a start because the connection user may not use `role`. It names every role of Headla that the user lacks, so
/// one statement is enough. None when the user may use `role`, or when it is not there.
pub(crate) async fn refusal(
    conn: &mut PgConnection,
    role: &str,
) -> Result<Option<DbError>, DbError> {
    let [anon, authenticated] = REQUEST_ROLES;
    let (user, roles): (String, Vec<String>) = sqlx::query_as(NOT_HELD)
        .bind([anon, authenticated, RETENTION_ROLE])
        .fetch_one(conn)
        .await
        .map_err(sql("could not read the roles of the database user"))?;
    let lacks = roles.iter().any(|r| r == role);
    Ok(lacks.then(|| DbError::RolesNotHeld {
        user,
        roles: roles.join(", "),
    }))
}
