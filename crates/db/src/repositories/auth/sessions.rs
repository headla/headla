//! The session repository: sign-in sessions with their refresh token (stored only as a
//! digest) and what the list of sessions shows. A session ends when its refresh token has
//! not been renewed within the idle timeout, when nothing has been done with it for that
//! long, or at its absolute time (OWASP Session Management Cheat Sheet, "Session Expiration").

use crate::repositories::users::role_change::{hold_as_checked, Checked};
use crate::{db_err, Db};
use async_trait::async_trait;
use headla_core::*;

/// A session to store. `created` and `absolute_until` are kept when a refresh token is renewed.
pub struct NewSession<'a> {
    pub id: &'a str,
    pub token_hash: &'a str,
    pub user_id: &'a str,
    /// Seconds the refresh token lasts from now (the idle timeout), never past the absolute time.
    pub ttl_secs: f64,
    /// Seconds until the absolute end of a new session (used when `absolute_until` is None).
    pub absolute_secs: f64,
    /// `YYYY-MM-DDTHH:MM:SSZ`; None = now plus `absolute_secs`.
    pub absolute_until: Option<&'a str>,
    /// Signed in with "Keep me signed in".
    pub persistent: bool,
    pub user_agent: &'a str,
    pub ip_address: Option<&'a str>,
    /// `YYYY-MM-DDTHH:MM:SSZ`; None = now.
    pub created: Option<&'a str>,
    /// The person's token version now; a renewal refuses the session once the person's version is another (#573).
    pub token_version: i64,
}

impl<'a> std::fmt::Debug for NewSession<'a> {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NewSession")
            .field("id", &self.id)
            .field("token_hash", &"[redacted]")
            .field("user_id", &self.user_id)
            .field("ttl_secs", &self.ttl_secs)
            .field("absolute_secs", &self.absolute_secs)
            .field("absolute_until", &self.absolute_until)
            .field("persistent", &self.persistent)
            .field("user_agent", &self.user_agent)
            .field("ip_address", &self.ip_address)
            .field("created", &self.created)
            .field("token_version", &self.token_version)
            .finish()
    }
}

/// A refresh token that was replaced: whether the session is persistent and how many seconds
/// the new token lasts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rotated {
    pub persistent: bool,
    pub secs: f64,
}

#[async_trait]
pub trait SessionRepository: Send + Sync {
    /// Store a session; returns how many seconds its refresh token works.
    async fn insert(&self, s: NewSession<'_>) -> ApiResult<f64>;
    /// Replace a session's refresh token (see [`Renew`]). A session that expired or ended is removed; see [`Attempt`].
    async fn renew(&self, r: Renew<'_>) -> ApiResult<Attempt<Renewed>>;
    /// The person and the session that has `token_hash` as its current refresh token, or as a replaced one still in its grace (see
    /// [`SessionRepository::take_replaced`]); it changes nothing. None: no session has it.
    async fn holder(&self, token_hash: &str) -> ApiResult<Option<Holder>>;
    /// Use the grace of a refresh token that a renewal replaced a moment ago, in the browser that renewed (issue #418). The grace ends
    /// with the first such call, so a replaced token is found once at most. A session that ended is removed; see [`Attempt`].
    async fn take_replaced(&self, r: Race<'_>) -> ApiResult<Attempt<()>>;
    /// What the refresh token `token_hash`, which no session holds as its current one, was (issues #751 and #853): replaced by a
    /// renewal or a re-authentication, or ended with its session, less than `idle_secs` ago. None: not known.
    async fn spent(&self, token_hash: &str, idle_secs: f64) -> ApiResult<Option<Spent>>;
    /// Remove a session by its refresh token; false when there was none.
    async fn delete(&self, token_hash: &str) -> ApiResult<bool>;
    /// End every session of a person; returns how many. Refused (409) when the person's roles are not as `checked` (#1122).
    async fn delete_for_user(&self, user_id: &str, checked: &Checked) -> ApiResult<u64>;
    /// End every session of a person except `keep`; returns how many.
    async fn delete_others(&self, user_id: &str, keep: &str) -> ApiResult<u64>;
    /// End one session of a person by its id; false when they have none like it. Refused (409) as `delete_for_user` is.
    async fn delete_one(&self, user_id: &str, id: &str, checked: &Checked) -> ApiResult<bool>;
    /// The person's sessions that have not ended, most recently active first.
    async fn list(&self, user_id: &str) -> ApiResult<Vec<Session>>;
    /// Whether the session is still alive: not past its absolute time and active within
    /// `idle_secs` (the refresh token's own expiry only matters when it is used to refresh). Also records the activity, at most once a minute, so this is
    /// cheap enough for every request.
    async fn touch(&self, id: &str, idle_secs: f64) -> ApiResult<bool>;
    /// Replace the refresh token of a session by a new one (after a re-authentication); the old
    /// one, and the one a renewal replaced before it, stop working. `version`, when given, is the person's token version a change
    /// of theirs raised (the value the raise returned): the session carries it from now on, and only when its own version was
    /// exactly one lower; a session that missed another raise is not renewed (#741). None when the session is gone or not renewed.
    async fn rotate(
        &self,
        id: &str,
        new_hash: &str,
        ttl_secs: f64,
        version: Option<i64>,
    ) -> ApiResult<Option<Rotated>>;
}

#[derive(Debug)]
pub struct PgSessionRepository {
    pub db: Db,
}

/// The columns of a session as the list shows them (times in UTC).
macro_rules! columns {
    () => {
        "token_hash, id, user_id, user_agent, ip_address, persistent, token_version::int8 AS token_version,
    to_char(created AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS created,
    to_char(last_active AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS last_active,
    to_char(absolute_until AT TIME ZONE 'UTC', 'YYYY-MM-DD\"T\"HH24:MI:SS\"Z\"') AS absolute_until"
    };
}

mod renewal;
mod row;
pub use renewal::{Attempt, Holder, Race, Renew, Renewed, Spent};
use row::Row;
#[cfg(test)]
#[path = "sessions/row_tests.rs"]
mod row_tests;

impl PgSessionRepository {
    /// Remove the session `one` of a person, or every session of theirs, while their roles are as `checked`; returns how many went.
    async fn end(&self, user_id: &str, one: Option<&str>, checked: &Checked) -> ApiResult<u64> {
        let mut tx = self.db.begin().await?;
        hold_as_checked(&mut tx, user_id, checked).await?;
        let sql =
            "DELETE FROM headla_sessions WHERE user_id = $1 AND ($2::text IS NULL OR id = $2)";
        let query = sqlx::query(sql).bind(user_id).bind(one);
        let gone = query.execute(&mut *tx).await;
        let gone = gone.map_err(|e| db_err(e, true))?.rows_affected();
        tx.commit().await.map_err(|e| db_err(e, true))?;
        Ok(gone)
    }
}

#[async_trait]
impl SessionRepository for PgSessionRepository {
    async fn insert(&self, s: NewSession<'_>) -> ApiResult<f64> {
        sqlx::query_scalar::<_, f64>(
            "INSERT INTO headla_sessions
                (token_hash, id, user_id, expires, absolute_until, persistent, user_agent, ip_address, created,
                 token_version)
             SELECT $1, $2, $3, LEAST(now() + make_interval(secs => $4), a.t), a.t, $5, $6, $7,
                    COALESCE($8::timestamptz, now()), $11::int8
             FROM (SELECT COALESCE($9::timestamptz, now() + make_interval(secs => $10)) AS t) a
             RETURNING extract(epoch FROM expires - now())::float8",
        )
        .bind(s.token_hash)
        .bind(s.id)
        .bind(s.user_id)
        .bind(s.ttl_secs)
        .bind(s.persistent)
        .bind(s.user_agent)
        .bind(s.ip_address)
        .bind(s.created)
        .bind(s.absolute_until)
        .bind(s.absolute_secs)
        .bind(s.token_version)
        .fetch_one(&self.db.pool)
        .await
        .map_err(|e| db_err(e, true))
    }

    async fn renew(&self, r: Renew<'_>) -> ApiResult<Attempt<Renewed>> {
        renewal::renew(&self.db, r).await
    }

    async fn holder(&self, token_hash: &str) -> ApiResult<Option<Holder>> {
        let sql = "SELECT user_id, id FROM headla_sessions
             WHERE token_hash = $1 OR (previous_hash = $1 AND previous_until > now())";
        let row: Option<(String, String)> = sqlx::query_as(sql)
            .bind(token_hash)
            .fetch_optional(&self.db.pool)
            .await
            .map_err(|e| db_err(e, false))?;
        Ok(row.map(|(user, session)| Holder { user, session }))
    }

    async fn take_replaced(&self, r: Race<'_>) -> ApiResult<Attempt<()>> {
        renewal::take_replaced(&self.db, r).await
    }

    async fn spent(&self, token_hash: &str, idle_secs: f64) -> ApiResult<Option<Spent>> {
        renewal::spent(&self.db, token_hash, idle_secs).await
    }

    async fn delete(&self, token_hash: &str) -> ApiResult<bool> {
        sqlx::query("DELETE FROM headla_sessions WHERE token_hash = $1")
            .bind(token_hash)
            .execute(&self.db.pool)
            .await
            .map(|d| d.rows_affected() > 0)
            .map_err(|e| db_err(e, true))
    }

    async fn delete_for_user(&self, user_id: &str, checked: &Checked) -> ApiResult<u64> {
        self.end(user_id, None, checked).await
    }

    async fn delete_others(&self, user_id: &str, keep: &str) -> ApiResult<u64> {
        sqlx::query("DELETE FROM headla_sessions WHERE user_id = $1 AND id <> $2")
            .bind(user_id)
            .bind(keep)
            .execute(&self.db.pool)
            .await
            .map(|d| d.rows_affected())
            .map_err(|e| db_err(e, true))
    }

    async fn delete_one(&self, user_id: &str, id: &str, checked: &Checked) -> ApiResult<bool> {
        Ok(self.end(user_id, Some(id), checked).await? > 0)
    }

    async fn list(&self, user_id: &str) -> ApiResult<Vec<Session>> {
        let sql = concat!(
            "SELECT true AS valid, ",
            columns!(),
            " FROM headla_sessions WHERE user_id = $1 AND expires > now() AND absolute_until > now()
             ORDER BY last_active DESC, created DESC"
        );
        let rows: Vec<Row> = sqlx::query_as(sql)
            .bind(user_id)
            .fetch_all(&self.db.pool)
            .await
            .map_err(|e| db_err(e, false))?;
        Ok(rows.into_iter().map(Session::from).collect())
    }

    async fn touch(&self, id: &str, idle_secs: f64) -> ApiResult<bool> {
        // One statement: the update only happens when the last activity is over a minute
        // old, and the answer is whether the session is alive (as it was before).
        sqlx::query_scalar::<_, bool>(
            "WITH touched AS (
                 UPDATE headla_sessions SET last_active = now()
                 WHERE id = $1 AND last_active < now() - interval '1 minute'
                   AND absolute_until > now()
                   AND last_active > now() - make_interval(secs => $2)
                 RETURNING 1)
             SELECT EXISTS (SELECT 1 FROM headla_sessions
                            WHERE id = $1 AND absolute_until > now()
                              AND last_active > now() - make_interval(secs => $2))",
        )
        .bind(id)
        .bind(idle_secs)
        .fetch_one(&self.db.pool)
        .await
        .map_err(|e| db_err(e, false))
    }

    async fn rotate(
        &self,
        id: &str,
        new_hash: &str,
        ttl_secs: f64,
        version: Option<i64>,
    ) -> ApiResult<Option<Rotated>> {
        let row: Option<(bool, f64)> = sqlx::query_as(
            "UPDATE headla_sessions
             SET token_hash = $2, previous_hash = NULL, previous_until = NULL,
                 token_version = COALESCE($4::int8, token_version),
                 expires = LEAST(now() + make_interval(secs => $3), absolute_until)
             WHERE id = $1 AND absolute_until > now()
               AND ($4::int8 IS NULL OR token_version = $4::int8 - 1)
             RETURNING persistent, extract(epoch FROM expires - now())::float8",
        )
        .bind(id)
        .bind(new_hash)
        .bind(ttl_secs)
        .bind(version)
        .fetch_optional(&self.db.pool)
        .await
        .map_err(|e| db_err(e, true))?;
        Ok(row.map(|(persistent, secs)| Rotated { persistent, secs }))
    }
}
