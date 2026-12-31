//! Renewing a session's refresh token (issue #418). The renewal replaces the token in one statement that locks the session's row,
//! so two renewals with the same token never both succeed, and it keeps the replaced token's digest with a grace of a few seconds: a
//! browser that left a page while the answer with the new token was on its way sends the replaced one from the next page, and the
//! service decides whether that browser may still have an access token (it never gets another refresh token for it). The digest stays
//! after the grace, until the next renewal of the session, so the renewal limit knows a replaced token from a guess (issue #751);
//! after that, and when the session is removed, `headla_spent_tokens` keeps it for an idle timeout (issue #853).

use crate::{db_err, Db};
use headla_core::*;

/// A renewal: the digest of the token sent, the digest of the one that replaces it, the seconds that matter and the token version the
/// caller signed the new access token with.
#[derive(Clone, Copy)]
pub struct Renew<'a> {
    pub old_hash: &'a str,
    pub new_hash: &'a str,
    /// Seconds the new refresh token lasts from now (the idle timeout), never past the absolute time.
    pub ttl_secs: f64,
    /// The idle timeout: a session not used for this long is no longer valid.
    pub idle_secs: f64,
    /// Seconds the replaced token is still known after the renewal.
    pub grace_secs: f64,
    /// The person's token version as the caller read it.
    pub version: i64,
}

impl std::fmt::Debug for Renew<'_> {
    /// The digests are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Renew")
            .field("old_hash", &"[redacted]")
            .field("new_hash", &"[redacted]")
            .field("ttl_secs", &self.ttl_secs)
            .field("idle_secs", &self.idle_secs)
            .field("grace_secs", &self.grace_secs)
            .field("version", &self.version)
            .finish()
    }
}

/// A raced use of a token that a renewal replaced: its digest, the browser that sends it, the idle timeout in seconds and the person's
/// token version as the caller read it.
#[derive(Clone, Copy)]
pub struct Race<'a> {
    pub token_hash: &'a str,
    pub user_agent: &'a str,
    pub idle_secs: f64,
    pub version: i64,
}

impl std::fmt::Debug for Race<'_> {
    /// The digest is left out: `{:?}` in a log line or a panic message must not write it.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Race")
            .field("token_hash", &"[redacted]")
            .field("user_agent", &self.user_agent)
            .field("idle_secs", &self.idle_secs)
            .field("version", &self.version)
            .finish()
    }
}

/// What a renewal made: whether the session is persistent and how many seconds the new token lasts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Renewed {
    pub persistent: bool,
    pub secs: f64,
}

/// What came of using a refresh token for its session. The statement that uses the token decides it with the session's row locked, so
/// a caller reads and signs everything before it and nothing after it (issue #1398).
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Attempt<T> {
    /// The token was used.
    Done(T),
    /// The session carries another token version than the caller read: a change of the person's own moved it since. Nothing was
    /// changed; read again and try again.
    Moved,
    /// The session was past its refresh lifetime, its absolute time or the idle timeout.
    Expired,
    /// The person is not active, or their token version was raised past the session's: the session was removed.
    Ended,
    /// No session has the token.
    Unknown,
}

/// What a use of the token of session `s` of the person `u` comes to, with the idle timeout and the version the caller read. A raise
/// that moves the session raises the person first, so a person's row from before it is a version lower, never higher: only a higher
/// one ends the session, and a session that moved while the statement waited for its row is not taken for an ended one.
macro_rules! found {
    ($idle:literal, $version:literal) => {
        concat!(
            "CASE WHEN s.expires <= now() OR s.absolute_until <= now()
                       OR s.last_active <= now() - make_interval(secs => ",
            $idle,
            ") THEN 'expired'
                  WHEN u.status <> 'active' OR u.token_version > s.token_version THEN 'ended'
                  WHEN s.token_version <> ",
            $version,
            "::int8 THEN 'moved'
                  ELSE 'done' END AS found
             FROM headla_sessions s JOIN headla_users u ON u.id = s.user_id"
        )
    };
}

/// The answer of the statement: the word of `found!`, None when no session has the token; `done` is what a used token gives.
fn attempt<T>(found: Option<&str>, done: T) -> Attempt<T> {
    let Some(found) = found else {
        return Attempt::Unknown;
    };
    match found {
        "done" => Attempt::Done(done),
        "moved" => Attempt::Moved,
        "expired" => Attempt::Expired,
        _ => Attempt::Ended,
    }
}

/// Replace the token `old_hash` by `new_hash` and keep `old_hash` as the replaced one for `grace_secs`. The row is locked first, so a
/// second renewal with the same token waits and then finds nothing. A session that expired or ended is never renewed: the same
/// statement removes it, so nothing the caller does afterwards can bring it back.
pub(super) async fn renew(db: &Db, r: Renew<'_>) -> ApiResult<Attempt<Renewed>> {
    let sql = concat!(
        "WITH old AS (
             SELECT s.token_hash AS sent, ",
        found!("$4", "$6"),
        " WHERE s.token_hash = $1 FOR UPDATE OF s),
         renewed AS (
             UPDATE headla_sessions SET token_hash = $2, previous_hash = old.sent,
                    previous_until = now() + make_interval(secs => $5), last_active = now(),
                    expires = LEAST(now() + make_interval(secs => $3), absolute_until)
             FROM old WHERE headla_sessions.token_hash = old.sent AND old.found = 'done'
             RETURNING persistent, extract(epoch FROM expires - now())::float8 AS secs),
         gone AS (
             DELETE FROM headla_sessions USING old
             WHERE headla_sessions.token_hash = old.sent AND old.found IN ('expired', 'ended'))
         SELECT old.found, COALESCE(renewed.persistent, false), COALESCE(renewed.secs, 0)
         FROM old LEFT JOIN renewed ON true"
    );
    let row: Option<(String, bool, f64)> = sqlx::query_as(sql)
        .bind(r.old_hash)
        .bind(r.new_hash)
        .bind(r.ttl_secs)
        .bind(r.idle_secs)
        .bind(r.grace_secs)
        .bind(r.version)
        .fetch_optional(&db.pool)
        .await
        .map_err(|e| db_err(e, true))?;
    let (found, persistent, secs) = row.map_or((None, false, 0.0), |(f, p, s)| (Some(f), p, s));
    Ok(attempt(found.as_deref(), Renewed { persistent, secs }))
}

/// Use the grace of the token `token_hash`, which a renewal replaced a moment ago, from the browser `user_agent`. The same statement
/// ends the grace, so two raced uses never both find it. The replaced token's digest stays (issue #751): a later use of it is still
/// known as a replaced token, which the renewal limit does not count.
pub(super) async fn take_replaced(db: &Db, r: Race<'_>) -> ApiResult<Attempt<()>> {
    let sql = concat!(
        "WITH held AS (
             SELECT s.id, ",
        found!("$2", "$4"),
        " WHERE s.previous_hash = $1 AND s.previous_until > now() AND s.user_agent = $3 FOR UPDATE OF s),
         taken AS (
             UPDATE headla_sessions SET previous_until = NULL FROM held
             WHERE headla_sessions.id = held.id AND held.found IN ('done', 'expired')),
         gone AS (
             DELETE FROM headla_sessions USING held
             WHERE headla_sessions.id = held.id AND held.found = 'ended')
         SELECT found FROM held"
    );
    let found: Option<String> = sqlx::query_scalar(sql)
        .bind(r.token_hash)
        .bind(r.idle_secs)
        .bind(r.user_agent)
        .bind(r.version)
        .fetch_optional(&db.pool)
        .await
        .map_err(|e| db_err(e, true))?;
    Ok(attempt(found.as_deref(), ()))
}

/// The session a refresh token could renew, and its person.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Holder {
    pub user: String,
    pub session: String,
}

/// What a refresh token no session holds as its current one was (issue #853).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Spent {
    /// A renewal or a re-authentication replaced it, and its session may still be there.
    Replaced,
    /// Its session was removed: it ended, was signed out or was ended by its person or an administrator.
    Ended,
}

/// What `token_hash` was: the token a session's last renewal replaced, or one in `headla_spent_tokens` that stopped working less
/// than `idle_secs` ago (the database keeps it there, see the migration of issue #853). None: no session ever held it, or too long
/// ago.
pub(super) async fn spent(db: &Db, token_hash: &str, idle_secs: f64) -> ApiResult<Option<Spent>> {
    let sql = "SELECT false FROM headla_sessions WHERE previous_hash = $1
               UNION ALL
               SELECT ended FROM headla_spent_tokens
               WHERE token_hash = $1 AND spent_at > now() - make_interval(secs => $2)
               LIMIT 1";
    let ended: Option<bool> = sqlx::query_scalar(sql)
        .bind(token_hash)
        .bind(idle_secs)
        .fetch_optional(&db.pool)
        .await
        .map_err(|e| db_err(e, false))?;
    Ok(ended.map(|e| if e { Spent::Ended } else { Spent::Replaced }))
}
