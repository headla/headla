//! The changes under test and the database backends they use (issue #846): a test pool notes the backend of every
//! connection a change takes from it, so a concurrency test counts only the changes' own backends, never a job of the
//! server that waits on the same rows at that moment.
//!
//! A change is known by its `tracing` span. A service hands a save of the permissions to a task of its own with the span of the request
//! (`crates/services/src/shared/saved.rs`), so the connections of that task are the change's too (issue #1872).

use sqlx::postgres::{PgConnection, PgPoolOptions};
use sqlx::PgPool;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;
use tracing::instrument::{Instrument, WithSubscriber};
use tracing::level_filters::LevelFilter;
use tracing::span::Id;
use tracing::{dispatcher, Dispatch, Metadata, Subscriber};
use tracing_subscriber::layer::{Context, Layer, SubscriberExt};

thread_local! {
    /// The changes whose spans this thread is in; the last one is running now.
    static RUNNING: RefCell<Vec<u64>> = const { RefCell::new(Vec::new()) };
}

fn running() -> Option<u64> {
    RUNNING.with_borrow(|all| all.last().copied())
}

static NEXT: AtomicU64 = AtomicU64::new(0);

/// The backend of each connection a change holds now (pid to change). One map for every test of this process: a pid
/// is unique on the database server they share.
static HELD: Mutex<BTreeMap<i32, u64>> = Mutex::new(BTreeMap::new());

fn held() -> MutexGuard<'static, BTreeMap<i32, u64>> {
    HELD.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Notes when a thread enters and leaves the span of the change, and keeps nothing else that is logged while it runs.
struct OneSpan(u64);

impl<S: Subscriber> Layer<S> for OneSpan {
    fn enabled(&self, of: &Metadata<'_>, _: Context<'_, S>) -> bool {
        of.is_span() && of.target() == module_path!()
    }
    fn max_level_hint(&self) -> Option<LevelFilter> {
        Some(LevelFilter::ERROR)
    }
    fn on_enter(&self, _: &Id, _: Context<'_, S>) {
        RUNNING.with_borrow_mut(|all| all.push(self.0));
    }
    fn on_exit(&self, _: &Id, _: Context<'_, S>) {
        RUNNING.with_borrow_mut(|all| all.pop());
    }
}

/// One change under test. Its backends are forgotten when it is dropped, also when the test panics.
#[derive(Debug)]
pub(crate) struct Change(u64);

impl Change {
    pub(crate) fn new() -> Change {
        Change(NEXT.fetch_add(1, Ordering::Relaxed))
    }

    /// Run `work` as this change: every connection it takes from a test pool reports its backend, also in a task that it hands its span to
    /// (`in_current_span`). Any other task it starts does not, like a job of the server.
    pub(crate) async fn run<F: Future>(&self, work: F) -> F::Output {
        let kept = Dispatch::new(tracing_subscriber::registry().with(OneSpan(self.0)));
        let span = dispatcher::with_default(&kept, || tracing::error_span!("change"));
        work.instrument(span).with_subscriber(kept).await
    }

    /// The backends of the connections this change holds now.
    pub(crate) fn pids(&self) -> Vec<i32> {
        let map = held();
        map.iter()
            .filter(|(_, c)| **c == self.0)
            .map(|(p, _)| *p)
            .collect()
    }
}

impl Drop for Change {
    fn drop(&mut self) {
        held().retain(|_, c| *c != self.0);
    }
}

/// Note the backend of `conn` as the running change's when a change takes it, and forget it when anything else takes it
/// (a job may reuse a connection a change gave back). Nothing is asked of the database while no change holds one.
async fn note(conn: &mut PgConnection) -> Result<(), sqlx::Error> {
    let change = running();
    if change.is_none() && held().is_empty() {
        return Ok(());
    }
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut *conn)
        .await?;
    let mut map = held();
    match change {
        Some(c) => map.insert(pid, c),
        None => map.remove(&pid),
    };
    Ok(())
}

/// Give `conn` the time limit of the work that takes it, as the server's pool does, and [`note`] it.
async fn taken(conn: &mut PgConnection, limit: Duration) -> Result<(), sqlx::Error> {
    headla_db::keep_time(conn, limit).await?;
    note(conn).await
}

/// A pool like `pool` (the same connection settings, size and wait) that notes the backends of the changes.
pub(crate) fn noting(pool: &PgPool) -> PgPool {
    // `note` belongs to the pool's hooks here, so the time limit (`headla_db::in_time`) is set beside it.
    let limit = headla_db::REQUEST_LIMIT;
    PgPoolOptions::new()
        .test_before_acquire(false)
        .max_connections(pool.options().get_max_connections())
        .acquire_timeout(Duration::from_secs(5))
        .after_connect(move |conn, _| Box::pin(taken(conn, limit)))
        .before_acquire(move |conn, _| {
            Box::pin(async move { taken(conn, limit).await.map(|()| true) })
        })
        .connect_lazy_with((*pool.connect_options()).clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A connection of `pool` and its backend.
    async fn taken_from(pool: PgPool) -> (sqlx::pool::PoolConnection<sqlx::Postgres>, i32) {
        let mut conn = pool.acquire().await.unwrap();
        let pid = sqlx::query_scalar("SELECT pg_backend_pid()");
        let pid = pid.fetch_one(&mut *conn).await.unwrap();
        (conn, pid)
    }

    // The closest existing test is `a_job_on_the_same_rows_does_not_stand_in_for_a_change` in wait_tests.rs: it shows a job beside two
    // whole changes, and that file is at its limit of lines.
    #[tokio::test]
    async fn a_task_with_the_span_of_a_change_is_part_of_it_and_any_other_task_is_not() {
        crate::with_env(false, |env| async move {
            let (change, pool) = (Change::new(), env.db.pool.others.clone());
            let work = async {
                let own = taken_from(pool.clone()).await;
                let part = tokio::spawn(taken_from(pool.clone()).in_current_span());
                let part = part.await.unwrap();
                let job = tokio::spawn(taken_from(pool.clone())).await.unwrap();
                [own, part, job]
            };
            let [own, part, job] = change.run(work).await;
            let mut pids = [own.1, part.1];
            pids.sort_unstable();
            assert_eq!(change.pids(), pids);
            // The change has ended: the next one to take its connection is not it.
            assert_eq!(running(), None);
            drop(own);
            let (_after, pid) = taken_from(pool).await;
            assert!(![part.1, job.1].contains(&pid));
            assert!(!change.pids().contains(&pid));
        })
        .await;
    }
}
