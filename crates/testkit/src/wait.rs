//! Waiting for the job workers in tests (issues #356, #434): the one limit both the integration tests
//! and the self-test give a worker to finish a job (a mail, a webhook delivery), and a wait for a count
//! of results that fails loudly, naming the count, when the limit passes; and a wait until changes under test are
//! blocked on a lock, and a run of two changes that holds them until both are blocked, so a concurrency test proves
//! they overlap (issue #609), counting only the changes' own backends (issue #846); and a run of many requests at the
//! same moment (issue #749).

use crate::changes::Change;
use std::future::Future;
use std::time::Duration;

/// How long a test waits for a job worker to finish its job. A busy build machine can take well over
/// 15 s for one job; a fast machine still ends the wait the moment the job is done.
pub const WORKER: Duration = Duration::from_secs(60);

/// How often `read` is looked at.
const POLL: Duration = Duration::from_millis(50);

/// Look at `read` until it has at least `n` items, at most `limit`, and return them. When the limit
/// passes with fewer, panic with "expected n <what> within l ms, got k after t ms", t being the time really waited,
/// so a test fails on the wait itself, not later on an index or content check that does not mention the timeout.
pub async fn at_least<T>(
    what: &str,
    n: usize,
    limit: Duration,
    mut read: impl FnMut() -> Vec<T>,
) -> Vec<T> {
    let start = std::time::Instant::now();
    loop {
        let found = read();
        if found.len() >= n {
            return found;
        }
        if start.elapsed() >= limit {
            let (l, t) = (limit.as_millis(), start.elapsed().as_millis());
            panic!(
                "expected {n} {what} within {l} ms, got {} after {t} ms",
                found.len()
            );
        }
        tokio::time::sleep(POLL).await;
    }
}

/// How long a concurrency test waits for its changes to block on a lock (issue #609).
pub const LOCKS: Duration = Duration::from_secs(5);

/// The backends that wait, directly or through another waiter, on a lock of the transaction running this query, and
/// of those the ones in `$1` (all when `$1` is null); then the locks those backends wait for, and the backend of each
/// other lock that backends connected to this database wait for (issue #738: the tests share one database, each in its own schema). A
/// backend counts as this database's by `pg_stat_activity.datname`, so one that holds no lock on anything of this
/// database (only its transaction id, or a role) is counted too (issue #846). `pg_stat_activity` is a snapshot that
/// stays the same for the whole transaction: [`look`] clears it before each reading.
const WAITERS: &str = "WITH RECURSIVE blocked(pid) AS (
       SELECT l.pid FROM pg_locks l WHERE NOT l.granted AND pg_backend_pid() = ANY(pg_blocking_pids(l.pid))
       UNION
       SELECT l.pid FROM pg_locks l JOIN blocked b ON b.pid = ANY(pg_blocking_pids(l.pid)) WHERE NOT l.granted),
     here(pid) AS (SELECT a.pid FROM pg_stat_activity a WHERE a.datname = current_database())
     SELECT (SELECT coalesce(array_agg(pid ORDER BY pid), '{}') FROM blocked WHERE $1::int4[] IS NULL OR pid = ANY($1)),
            (SELECT coalesce(string_agg(l.locktype || ' ' || l.mode || ' by ' || l.pid, ', '), 'none')
               FROM pg_locks l WHERE NOT l.granted AND l.pid IN (SELECT pid FROM blocked)),
            (SELECT coalesce(array_agg(l.pid ORDER BY l.pid), '{}') FROM pg_locks l WHERE NOT l.granted
               AND l.pid NOT IN (SELECT pid FROM blocked) AND l.pid IN (SELECT pid FROM here))";

/// One reading of the lock table: the backends of `among` (all when `None`) that wait behind `held`, the locks the
/// backends behind it wait for, and the backend of each other lock this database waits for.
async fn look(
    held: &mut sqlx::PgConnection,
    among: Option<&[i32]>,
) -> (Vec<i32>, String, Vec<i32>) {
    let read = |e: sqlx::Error| -> ! { panic!("reading the locks: {e}") };
    sqlx::query("SELECT pg_stat_clear_snapshot()")
        .execute(&mut *held)
        .await
        .unwrap_or_else(|e| read(e));
    sqlx::query_as(WAITERS)
        .bind(among)
        .fetch_one(&mut *held)
        .await
        .unwrap_or_else(|e| read(e))
}

/// Read the lock table until `enough` holds for the backends of `among()` that wait behind `held`, at most `limit`, and
/// return them. When `limit` passes, panic with `wanted()`, the count, the time really waited, and the locks this
/// database waits for.
async fn until(
    held: &mut sqlx::PgConnection,
    limit: Duration,
    among: impl Fn() -> Option<Vec<i32>>,
    enough: impl Fn(&[i32]) -> bool,
    wanted: impl Fn() -> String,
) -> Vec<i32> {
    let start = std::time::Instant::now();
    loop {
        let (found, behind, others) = look(held, among().as_deref()).await;
        if enough(&found) {
            return found;
        }
        if start.elapsed() >= limit {
            let (l, t, count) = (limit.as_millis(), start.elapsed().as_millis(), found.len());
            panic!(
                "expected {} waiting behind this transaction within {l} ms, got {count} after {t} ms; \
                 locks waited for behind it: {behind}; other locks waited for in this database: {} by {others:?}",
                wanted(),
                others.len()
            );
        }
        tokio::time::sleep(POLL).await;
    }
}

/// Wait until at least `n` other backends are blocked behind `held` (an open transaction that holds rows a change
/// needs), and return them. When `limit` passes with fewer, panic with the count, the time really waited, and the
/// locks this database waits for.
pub async fn wait_for_lock_waiters(
    held: &mut sqlx::PgConnection,
    n: i64,
    limit: Duration,
) -> Vec<i32> {
    waiters(held, n, None, limit).await
}

/// Like [`wait_for_lock_waiters`], but count only the backends in `among`: another backend that happens to wait on
/// the same lock, such as a job writing the same row, does not count (issue #738).
pub async fn wait_for_lock_waiters_among(
    held: &mut sqlx::PgConnection,
    n: i64,
    among: &[i32],
    limit: Duration,
) -> Vec<i32> {
    waiters(held, n, Some(among), limit).await
}

async fn waiters(
    held: &mut sqlx::PgConnection,
    n: i64,
    among: Option<&[i32]>,
    limit: Duration,
) -> Vec<i32> {
    let s = if n == 1 { "" } else { "s" };
    let of = among.map(|p| format!(" of {p:?}")).unwrap_or_default();
    let enough = |found: &[i32]| i64::try_from(found.len()).unwrap_or(i64::MAX) >= n;
    until(
        held,
        limit,
        || among.map(<[i32]>::to_vec),
        enough,
        || format!("{n} backend{s}{of}"),
    )
    .await
}

/// Wait until a backend of each of `changes` is blocked behind `held` (issue #846): only the backends the changes'
/// own connections report count, so a job that waits on the same rows cannot take a change's place.
async fn each_waiting(held: &mut sqlx::PgConnection, changes: &[&Change]) -> Vec<i32> {
    let among = || Some(changes.iter().flat_map(|c| c.pids()).collect::<Vec<i32>>());
    let enough = |found: &[i32]| {
        changes
            .iter()
            .all(|c| c.pids().iter().any(|p| found.contains(p)))
    };
    let wanted = || {
        let pids: Vec<Vec<i32>> = changes.iter().map(|c| c.pids()).collect();
        format!("a backend of each change (their backends now: {pids:?})")
    };
    until(held, LOCKS, among, enough, wanted).await
}

/// Run the changes `a` and `b` of the people `users` so their transactions overlap from start to commit (issue #609).
/// The test holds the people's rows until both changes wait behind them; it then holds the revision row, which every
/// change writes after its own checks and just before it commits, and lets go only when both wait behind it again. So
/// each change has read the database before the other one commits, whatever the speed of the machine. Both waits count
/// only the backends of connections `a` and `b` take in their own task (issue #846) or in a task that they give their span,
/// as the services do for a save of the permissions (issue #1872). So a job that writes a person's row or the revision row at the
/// same time cannot stand in for a change. `b` starts once `a` waits, so `a` comes first in every
/// queue for a row both lock: two saves of a person write in the order `a`, `b` (issue #1294).
pub async fn overlapping<A: Future, B: Future>(
    pool: &sqlx::PgPool,
    users: &[&str],
    a: A,
    b: B,
) -> (A::Output, B::Output) {
    let fail = |e: sqlx::Error| -> ! { panic!("holding the rows: {e}") };
    let (one, two) = (Change::new(), Change::new());
    let first_waits = tokio::sync::Notify::new();
    let mut held = pool.begin().await.unwrap_or_else(|e| fail(e));
    sqlx::query("SELECT id FROM headla_users WHERE id = ANY($1) FOR UPDATE")
        .bind(users)
        .execute(&mut *held)
        .await
        .unwrap_or_else(|e| fail(e));
    let release = async {
        each_waiting(&mut held, &[&one]).await;
        first_waits.notify_one();
        each_waiting(&mut held, &[&one, &two]).await;
        let mut gate = pool.begin().await.unwrap_or_else(|e| fail(e));
        sqlx::query("SELECT id FROM headla_settings WHERE id = 1 FOR UPDATE")
            .execute(&mut *gate)
            .await
            .unwrap_or_else(|e| fail(e));
        held.commit().await.unwrap_or_else(|e| fail(e));
        each_waiting(&mut gate, &[&one, &two]).await;
        gate.commit().await.unwrap_or_else(|e| fail(e));
    };
    let second = async {
        first_waits.notified().await;
        b.await
    };
    let (a, b, ()) = tokio::join!(one.run(a), two.run(second), release);
    (a, b)
}

/// Run `change` while another transaction has done `sql` and not committed it: that transaction commits once `change` waits
/// for it, so `change` has made every read it makes without a lock before `sql` counts, whatever the speed of the machine
/// (issue #1111). `sql` has to write a row that `change` locks.
pub async fn beside<F: Future>(pool: &sqlx::PgPool, sql: &'static str, change: F) -> F::Output {
    let fail = |e: sqlx::Error| -> ! { panic!("{sql}: {e}") };
    let mut held = pool.begin().await.unwrap_or_else(|e| fail(e));
    let done = sqlx::query(sql).execute(&mut *held).await;
    let rows = done.unwrap_or_else(|e| fail(e)).rows_affected();
    assert_ne!(rows, 0, "{sql} reached no row");
    let release = async {
        wait_for_lock_waiters(&mut held, 1, LOCKS).await;
        held.commit().await.unwrap_or_else(|e| fail(e));
    };
    tokio::join!(change, release).0
}

/// Run every future of `all` at once on this task and give their answers in order (issue #749): each one runs until it
/// first waits before any of them finishes, so requests sent together really meet in the code under test.
pub async fn together<F: Future>(all: impl IntoIterator<Item = F>) -> Vec<F::Output> {
    futures::future::join_all(all).await
}

#[cfg(test)]
#[path = "wait_tests.rs"]
mod tests;
