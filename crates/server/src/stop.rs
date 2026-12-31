//! What asks a running `headla` to stop: Ctrl+C (SIGINT) and SIGTERM, which service managers and `docker stop` send (issue #1472).
//! A process without a handler ends at once on SIGTERM, in the middle of a job, and process 1 of a container ignores it, so the
//! container is killed after its time ran out. Windows has only Ctrl+C.
//!
//! The order of a stop: the web server first (`headla::connections::serve_until`), because a request can still queue a job; then the
//! workers; the log export last, so it also sends what the others logged at their end (issue #1529). Each has a time limit.

use headla_jobs::Workers;
use headla_services::activity::export::run::Exporter;
use std::future::Future;
use std::sync::Arc;
use std::time::Duration;
use tokio::task::JoinHandle;

/// How long the open requests get to finish when the server stops.
pub const REQUESTS_LIMIT: Duration = Duration::from_secs(10);

/// How long the last pass of the log export may take. Every sink has all of it, because they are served side by side. What it does not send waits in the database for the next start.
const LAST_EXPORT_LIMIT: Duration = Duration::from_secs(5);

/// Stop the workers (running jobs finish first), then the log export after one more pass.
pub async fn in_background(workers: Option<Workers>, exporter: Option<Arc<Exporter>>) {
    if let Some(workers) = workers {
        workers.stop().await;
    }
    if let Some(exporter) = exporter {
        let last = tokio::time::timeout(LAST_EXPORT_LIMIT, exporter.stop());
        if last.await.is_err() {
            tracing::warn!("the last pass of the log export did not end in time; the next start sends the rest");
        }
    }
}

/// Wait until the web server in the task `serving` has ended; the exit code of the process. A task that panicked is an error (issue #1721):
/// a service manager that restarts Headla only after a failure would leave it down after a 0.
pub async fn code_of(serving: JoinHandle<()>) -> i32 {
    match serving.await {
        Ok(()) => 0,
        Err(why) => {
            tracing::error!(%why, "the web server ended by itself; Headla stops");
            1
        }
    }
}

/// Listen for the signals from this call on; the future ends when the first of them has come, also when it came before the
/// first wait. A signal that cannot be listened for is logged, and still ends the process as the system does it.
#[cfg(unix)]
pub fn asked() -> impl Future<Output = ()> {
    use tokio::signal::unix::SignalKind;
    let interrupt = one(SignalKind::interrupt(), "Ctrl+C");
    let terminate = one(SignalKind::terminate(), "SIGTERM");
    async move {
        tokio::select! {
            () = interrupt => {}
            () = terminate => {}
        }
    }
}

/// The part of a start that a stop waits for, because half of it must not stay: the demo content with its logins (issue #1690).
/// The one permit is free unless such work is running or has failed.
#[derive(Debug)]
pub struct Whole(tokio::sync::Semaphore);

impl Default for Whole {
    fn default() -> Whole {
        Whole(tokio::sync::Semaphore::new(1))
    }
}

impl Whole {
    /// Do `work`; [`unless_asked`] does not cut it. When it fails the permit never comes back: the start still has to tidy up before it
    /// gives the error, and a stop that cut it there would hide the error.
    pub(crate) async fn run<T, E>(&self, work: impl Future<Output = Result<T, E>>) -> Result<T, E> {
        let held = self.0.acquire().await;
        let done = work.await;
        if let (Err(_), Ok(permit)) = (&done, held) {
            permit.forget();
        }
        done
    }
}

/// Run `start` unless the signal in `asked` comes first (issue #1530): `None` then, and `start` is dropped, so a connection that
/// waits for the lock of another start is closed and a migration that is cut is rolled back. Work that `start` does in `whole` is
/// finished first, and when it fails, `start` goes on to its end and its error is given.
pub async fn unless_asked<T, E>(
    asked: &mut (impl Future<Output = ()> + Unpin),
    start: impl Future<Output = Result<T, E>>,
    whole: &Whole,
) -> Result<Option<T>, E> {
    let mut start = std::pin::pin!(start);
    tokio::select! {
        () = asked => {}
        started = &mut start => return started.map(Some),
    }
    tokio::select! {
        started = &mut start => started.map(|_| None),
        _free = whole.0.acquire() => Ok(None),
    }
}

/// Wait for Ctrl+C.
#[cfg(not(unix))]
pub fn asked() -> impl Future<Output = ()> {
    async {
        let _ = tokio::signal::ctrl_c().await;
    }
}

/// Listen for one signal from now on; the future ends when it has come.
#[cfg(unix)]
fn one(kind: tokio::signal::unix::SignalKind, name: &'static str) -> impl Future<Output = ()> {
    let heard = tokio::signal::unix::signal(kind);
    if let Err(why) = &heard {
        tracing::warn!(%why, "could not listen for {name}; it ends Headla at once");
    }
    async move {
        match heard {
            Ok(mut signal) => {
                signal.recv().await;
            }
            Err(_) => std::future::pending().await,
        }
    }
}

#[cfg(test)]
#[path = "stop_tests.rs"]
mod tests;
