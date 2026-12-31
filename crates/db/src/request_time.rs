//! The time limit of the statements a request starts (issues #1491 and #1583; OWASP ASVS 5.0.0 V15.2.2 and V13.1.3). The server has a few
//! database connections, so statements that are slow or wait behind a lock would soon hold all of them and every other request would wait.
//! The API runs each request in [`in_request`]. A connection is told its limit when it is taken from the pool ([`in_time`]), so every
//! statement of a request has it, whatever way it reaches the database: PostgreSQL ends one that takes longer than
//! `DbConfig::request_limit`. An export ([`in_long_read`]) may read for longer, but waits for a lock no longer than that. What runs
//! elsewhere (the migrations, the jobs but for the scheduled changes of items) keeps its own time, and so does a change of the data model
//! with its indexes ([`Db::begin_model_change`]). A statement of a caller who is not signed in ends sooner, at [`VISITOR_LIMIT`], a
//! sign-in's too, and so does one of their exports (issue #1861).

use crate::visitors::{whose_work, Whose};
use crate::{ChangeTx, Db, VISITOR_LIMIT};
use headla_core::{ApiError, ApiResult};
use sqlx::postgres::{PgConnection, PgPoolOptions};
use sqlx::AssertSqlSafe;
use std::future::Future;
use std::time::Duration;

/// How long one statement of a request may take unless the operator says otherwise (`HEADLA_QUERY_SECONDS`).
pub const REQUEST_LIMIT: Duration = Duration::from_secs(30);

/// PostgreSQL compiles a statement it expects to be expensive (JIT) each time it runs, which took longer than most searches do (issue #1772).
const NO_JIT: &str = "SET jit = off";

/// How long the statements of the running work may take.
#[derive(Clone, Copy)]
enum Pace {
    /// Each one ends at the limit.
    Request,
    /// Each one may work as long as it needs, and ends when it waits for a lock for longer than the limit.
    LongRead,
    /// No limit but the operator's own (a `statement_timeout` of the database or its user).
    Own,
}

tokio::task_local! {
    /// The pace of the running work; not set outside a request, which is [`Pace::Own`].
    static PACE: Pace;
}

/// Run `work` as a request: its statements have the time limit. A task it starts (`tokio::spawn`) does not belong to it.
pub async fn in_request<F: Future>(work: F) -> F::Output {
    PACE.scope(Pace::Request, work).await
}

/// Run `work`, a read that is meant to take long (an export): only its wait for a lock has the time limit.
pub async fn in_long_read<T>(work: impl Future<Output = ApiResult<T>>) -> ApiResult<T> {
    PACE.scope(Pace::LongRead, work).await
}

/// Run `work`, a part of a request that has to end however long it takes, without the time limit.
pub async fn at_own_pace<T>(work: impl Future<Output = ApiResult<T>>) -> ApiResult<T> {
    PACE.scope(Pace::Own, work).await
}

/// `wait` for something in this process, such as a turn: in a request no longer than `limit`, which then answers like a statement that took
/// too long.
pub(crate) async fn in_limit<T>(limit: Duration, wait: impl Future<Output = T>) -> ApiResult<T> {
    if matches!(PACE.try_with(|pace| *pace), Err(_) | Ok(Pace::Own)) {
        return Ok(wait.await);
    }
    let waited = tokio::time::timeout(limit, wait).await;
    waited.map_err(|_| {
        tracing::warn!("a request was ended: its turn did not come in time");
        ApiError::TookTooLong
    })
}

/// Give `conn`, just taken from its pool, the time limit of the work that takes it, and take away the one of the work before.
pub async fn keep_time(conn: &mut PgConnection, limit: Duration) -> Result<(), sqlx::Error> {
    let visitor = whose_work() != Whose::Person;
    let most = VISITOR_LIMIT.as_millis();
    let ms = if visitor {
        limit.as_millis().min(most)
    } else {
        limit.as_millis()
    };
    let set = match PACE.try_with(|pace| *pace).unwrap_or(Pace::Own) {
        Pace::LongRead if visitor => {
            format!("SET statement_timeout = {most}; SET lock_timeout = {ms}")
        }
        Pace::Request => format!("SET statement_timeout = {ms}; RESET lock_timeout"),
        Pace::LongRead => format!("RESET statement_timeout; SET lock_timeout = {ms}"),
        Pace::Own => "RESET statement_timeout; RESET lock_timeout".into(),
    };
    let done = sqlx::raw_sql(AssertSqlSafe(set)).execute(conn).await;
    done.map(|_| ())
}

/// `pool` with every connection keeping the time of the work that takes it. This takes the place of the pool's own test of a connection
/// that stood idle, so it costs no round trip: one that does not answer is replaced as before.
pub fn in_time(pool: PgPoolOptions, limit: Duration) -> PgPoolOptions {
    pool.test_before_acquire(false)
        .after_connect(move |conn, _| {
            Box::pin(async move {
                sqlx::raw_sql(NO_JIT).execute(&mut *conn).await?;
                keep_time(conn, limit).await
            })
        })
        .before_acquire(move |conn, _| {
            Box::pin(async move { keep_time(conn, limit).await.map(|()| true) })
        })
}

impl Db {
    /// [`Db::begin_in_turn`] for a change of the data model, which takes the time it needs in a request too: it can build an index or fill a
    /// column of a large collection, and waits for the writes under way on it.
    pub(crate) async fn begin_model_change(&self) -> ApiResult<ChangeTx> {
        at_own_pace(self.begin_in_turn()).await
    }
}
