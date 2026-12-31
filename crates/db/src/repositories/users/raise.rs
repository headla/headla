//! Raising a person's token version (#573, #575, #741). A raise ends every session of the person: a session carries the version
//! it was made with, and a renewal or an access token of an older version is refused. The new version is always computed by
//! PostgreSQL (`token_version + 1`, under the row lock of the person), never in Rust, so two raises that overlap raise it by two
//! and a session made between them ends at the second one.

use crate::{db_err, Tx};
use headla_core::*;
use sqlx::Postgres;

/// What a save of a person does to their token version.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Raise<'a> {
    /// The version stays as it is.
    No,
    /// The version goes up by one: every session of the person ends.
    EndAll,
    /// As `EndAll`, and the session with this id moves to the new version in the same transaction when its version was
    /// exactly one lower (the person's own session after their own password change).
    EndOthers(&'a str),
}

/// The person's token version after a save, and whether the session of [`Raise::EndOthers`] moved to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Saved {
    pub version: i64,
    pub kept: bool,
}

/// A person whose token version a change raised, and the version it raised them to.
#[derive(Debug, Clone, PartialEq, Eq, sqlx::FromRow)]
pub struct Raised {
    pub user: String,
    pub version: i64,
}

/// The only statement that raises a token version.
const RAISE: &str = "UPDATE headla_users SET token_version = token_version + 1 WHERE id = ANY($1)
    RETURNING id AS user, token_version::int8 AS version";
const CURRENT: &str = "SELECT token_version::int8 FROM headla_users WHERE id = $1";
const CARRY: &str = "UPDATE headla_sessions SET token_version = $3::int8
    WHERE id = $2 AND user_id = $1 AND token_version = $3::int8 - 1";

/// Raise the token version of each person in `ids` by one, in the transaction `tx`.
pub(crate) async fn raise(tx: &mut Tx, ids: &[String]) -> ApiResult<Vec<Raised>> {
    raise_on(tx, ids).await.map_err(|e| db_err(e, true))
}

/// [`raise`] on a connection that is already inside a transaction, with the database error as it is (the start-up step
/// that keeps the superuser flag to the Administrator role reports plain database errors, #747).
pub(crate) async fn raise_on(
    conn: &mut sqlx::PgConnection,
    ids: &[String],
) -> Result<Vec<Raised>, sqlx::Error> {
    sqlx::query_as::<Postgres, Raised>(RAISE)
        .bind(ids)
        .fetch_all(conn)
        .await
}

/// Apply `raise` to the person `id` in the transaction `tx`; gives their version after it.
pub(crate) async fn apply(tx: &mut Tx, id: &str, raise: Raise<'_>) -> ApiResult<Saved> {
    let fail = |e| db_err(e, true);
    let version = match raise {
        Raise::No => sqlx::query_scalar::<Postgres, i64>(CURRENT)
            .bind(id)
            .fetch_optional(&mut **tx)
            .await
            .map_err(fail)?,
        Raise::EndAll | Raise::EndOthers(_) => {
            let ids = [id.to_string()];
            self::raise(tx, &ids).await?.first().map(|r| r.version)
        }
    };
    let version = version.ok_or_else(ApiError::forbidden)?;
    let Raise::EndOthers(session) = raise else {
        return Ok(Saved {
            version,
            kept: false,
        });
    };
    let carried = sqlx::query(CARRY)
        .bind(id)
        .bind(session)
        .bind(version)
        .execute(&mut **tx)
        .await
        .map_err(fail)?;
    Ok(Saved {
        version,
        kept: carried.rows_affected() == 1,
    })
}
