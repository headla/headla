//! The request database roles, and the `auth` schema with its functions (`auth_functions.rs`). Idempotent.

use super::auth_functions::{
    auth_functions, AUTH_FUNCTION_ARGUMENTS, AUTH_FUNCTION_NAMES, AUTH_FUNCTION_RETURNS,
};
use super::auth_lock::WRITE_AUTH_FUNCTIONS;
use super::auth_retry::{after_failure, pause};
use super::held_roles::refusal;
use super::REQUEST_ROLES;
use crate::error::sql;
use crate::{ddl, shared, DbError};
use sqlx::{AssertSqlSafe, Connection, PgConnection};

/// The `auth` routines under one of the names `$1` that `CREATE OR REPLACE FUNCTION` cannot turn into the expected
/// function: an overload (other arguments than `$2` names, with or without a default, which can make a call
/// ambiguous), a procedure or aggregate, a set-returning function, or another return type than `$3` names.
const STALE: &str = "SELECT p.oid::regprocedure::text FROM pg_proc p
    JOIN unnest($1::text[], $2::text[], $3::text[]) AS e(name, takes, returns) ON e.name = p.proname::text
    WHERE p.pronamespace = to_regnamespace('auth')
      AND NOT (pg_get_function_arguments(p.oid) = e.takes AND p.prokind = 'f' AND NOT p.proretset AND p.prorettype = e.returns::regtype)
    ORDER BY 1";

async fn create_roles(conn: &mut PgConnection) -> Result<(), DbError> {
    for role in REQUEST_ROLES {
        shared::ROLE
            .ensure(conn, role, ddl::create_role(role))
            .await?;
        // Lets the connection user switch to the role even when it isn't a superuser. A user that already holds the role may see it
        // refused; the start goes on, and the reason is in the debug log. For a user without the role every request would fail.
        if let Err(e) = ddl::run(conn, ddl::grant_role_to_current_user(role)).await {
            tracing::debug!(role, error = %e, "the request role was not granted to the connection user");
            if let Some(refused) = refusal(conn, role).await? {
                return Err(refused);
            }
        }
    }
    Ok(())
}

/// The md5 checksum of the stored definitions (`pg_get_functiondef`) of every `auth` routine named in `$2`, whatever
/// its arguments, so a body edited by hand or an overload added under the same name changes it. An aggregate has no
/// such definition: its signature and kind stand in for it.
macro_rules! stored_sum {
    () => {
        "(SELECT md5(coalesce(string_agg(CASE WHEN p.prokind IN ('f', 'p') THEN pg_get_functiondef(p.oid)
              ELSE p.oid::regprocedure::text || p.prokind::text END, '' ORDER BY p.oid::regprocedure::text), ''))
          FROM pg_proc p WHERE p.pronamespace = to_regnamespace('auth') AND p.proname::text = ANY($2))"
    };
}

/// Whether the shared `auth` schema is complete and current: its comment holds the checksum of the text that wrote
/// the functions followed by the checksum of their stored definitions, every function of `AUTH_FUNCTION_NAMES`
/// exists with its arguments, and both request roles may use the schema.
const CURRENT: &str = concat!(
    "SELECT coalesce(CASE WHEN to_regnamespace('auth') IS NULL THEN false ELSE
    obj_description(to_regnamespace('auth'), 'pg_namespace') = md5($1) || ",
    stored_sum!(),
    "
    AND (SELECT count(*) FROM pg_proc p JOIN unnest($2::text[], $4::text[]) AS e(name, takes)
         ON e.name = p.proname::text AND e.takes = pg_get_function_arguments(p.oid)
         WHERE p.pronamespace = to_regnamespace('auth')) = cardinality($2)
    AND (SELECT bool_and(has_schema_privilege(r, 'auth', 'USAGE')) FROM unnest($3::text[]) AS r) END, false)"
);

/// The mark a start records in the schema comment once the functions are written: `md5($1)` and the stored checksum.
const MARK: &str = concat!("SELECT md5($1) || ", stored_sum!());

/// The functions are shared by every project schema of the database. Rewriting them takes locks that cross with
/// the policy builds of another environment, so they are written only when the schema is not complete and current.
async fn functions_are_current(conn: &mut PgConnection) -> Result<bool, DbError> {
    sqlx::query_scalar(CURRENT)
        .bind(auth_functions())
        .bind(&AUTH_FUNCTION_NAMES[..])
        .bind(&REQUEST_ROLES[..])
        .bind(&AUTH_FUNCTION_ARGUMENTS[..])
        .fetch_one(&mut *conn)
        .await
        .map_err(sql("could not read the auth functions version"))
}

/// The text that writes the functions and lets the request roles use the schema.
fn write_script() -> String {
    let grant = ddl::grant_schema_usage("auth", &REQUEST_ROLES);
    format!("{}\n{grant};", auth_functions())
}

/// The text that records `mark` in the schema comment. `mark` is two md5 checksums: anything but 64 hex digits is
/// refused, so it can never end the quoted comment.
fn comment_script(mark: &str) -> Result<String, sqlx::Error> {
    if mark.len() != 64 || !mark.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err(sqlx::Error::Protocol(format!(
            "the checksum {mark:?} is not md5 hex"
        )));
    }
    Ok(format!("COMMENT ON SCHEMA auth IS '{mark}'"))
}

/// Drops every routine of `STALE`, so the script that follows can write each function. The drop has no `CASCADE`: a
/// policy of any project that still depends on such a routine stops the start with the database's error, instead of
/// losing the policy.
async fn drop_stale(conn: &mut PgConnection) -> Result<(), sqlx::Error> {
    let stale: Vec<String> = sqlx::query_scalar(STALE)
        .bind(&AUTH_FUNCTION_NAMES[..])
        .bind(&AUTH_FUNCTION_ARGUMENTS[..])
        .bind(&AUTH_FUNCTION_RETURNS[..])
        .fetch_all(&mut *conn)
        .await?;
    for routine in stale {
        // `regprocedure` output is the quoted signature PostgreSQL prints itself, never text from a request.
        sqlx::raw_sql(AssertSqlSafe(format!("DROP ROUTINE {routine}")))
            .execute(&mut *conn)
            .await?;
    }
    Ok(())
}

/// The script in one transaction that first takes the lock every policy writer shares (see `auth_lock.rs`), so a
/// project that starts never deadlocks with another project that rebuilds its policies, and two starts never grant
/// the schema at the same moment ("tuple concurrently updated"). Stale routines are dropped first (`drop_stale`);
/// the comment is written last, from the definitions as stored.
async fn write_auth_functions(conn: &mut PgConnection, script: &str) -> Result<(), sqlx::Error> {
    let mut tx = conn.begin().await?;
    sqlx::query(WRITE_AUTH_FUNCTIONS).execute(&mut *tx).await?;
    drop_stale(&mut tx).await?;
    sqlx::raw_sql(AssertSqlSafe(script.to_owned()))
        .execute(&mut *tx)
        .await?;
    let mark: String = sqlx::query_scalar(MARK)
        .bind(auth_functions())
        .bind(&AUTH_FUNCTION_NAMES[..])
        .fetch_one(&mut *tx)
        .await?;
    sqlx::raw_sql(AssertSqlSafe(comment_script(&mark)?))
        .execute(&mut *tx)
        .await?;
    tx.commit().await
}

async fn create_auth_functions(conn: &mut PgConnection) -> Result<(), DbError> {
    if functions_are_current(conn).await? {
        return Ok(());
    }
    let script = write_script();
    let mut attempt = 0;
    loop {
        match write_auth_functions(conn, &script).await {
            Ok(()) => return Ok(()),
            Err(e) => {
                attempt = after_failure(e, attempt)
                    .map_err(sql("could not create the auth functions"))?;
                pause(attempt).await;
            }
        }
    }
}

/// Database roles, the auth schema and its functions, and schema usage for the roles.
pub(crate) async fn setup(conn: &mut PgConnection) -> Result<(), DbError> {
    create_roles(conn).await?;
    create_auth_functions(conn).await?;
    let schema: String = sqlx::query_scalar("SELECT current_schema()")
        .fetch_one(&mut *conn)
        .await
        .map_err(sql("could not read the current schema"))?;
    ddl::run(conn, ddl::grant_schema_usage(&schema, &REQUEST_ROLES))
        .await
        .map_err(sql("could not grant schema usage"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Issue #728: the checksum goes into the SQL text only when it is md5 hex. Issue #871: the comment holds two
    /// checksums (the text and the stored definitions), so it is 64 hex digits.
    #[test]
    fn a_checksum_that_is_not_md5_hex_is_refused() {
        let mark = "0123456789abcdefABCDEF01234567890123456789abcdefABCDEF0123456789";
        let comment = comment_script(mark).expect("md5 hex is accepted");
        assert_eq!(comment, format!("COMMENT ON SCHEMA auth IS '{mark}'"));
        assert!(write_script().ends_with(
            "GRANT USAGE ON SCHEMA \"auth\" TO \"headla_anon\", \"headla_authenticated\";"
        ));
        for bad in [
            "",
            "0123",
            "0123456789abcdefABCDEF0123456789",
            "x'; DROP SCHEMA auth; --0123456789012345678901234567890123456789012",
            "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdeg",
        ] {
            assert!(comment_script(bad).is_err(), "{bad:?}");
        }
    }
}

/// The database case of the role setup; it lives under `tests/` because it reads `DATABASE_URL` from the environment.
#[cfg(test)]
#[path = "tests/db_roles.rs"]
mod db_tests;
