//! One poll loop for the integration tests (issue #439): ask a probe again and again until it says it is done, or the time is up.
//! Work that ends a moment after the request that started it (a queue job, a delivery record, a reconnect) is waited for here,
//! not in a hand-written loop in each test file.

use std::future::Future;
use std::ops::ControlFlow;
use std::time::{Duration, Instant};

/// How long to wait between two runs of the probe.
const PAUSE: Duration = Duration::from_millis(100);

/// Run `probe` until it answers `Break`, for at most `secs` seconds, and give back the value of its last answer. The probe runs at
/// least once. On a timeout the value of the last `Continue` comes back, so the test's assertion can show what was seen instead.
pub async fn until_async<T, F, Fut>(secs: u64, mut probe: F) -> T
where
    F: FnMut() -> Fut,
    Fut: Future<Output = ControlFlow<T, T>>,
{
    let limit = Instant::now() + Duration::from_secs(secs);
    loop {
        match probe().await {
            ControlFlow::Break(done) => return done,
            ControlFlow::Continue(seen) if Instant::now() >= limit => return seen,
            ControlFlow::Continue(_) => tokio::time::sleep(PAUSE).await,
        }
    }
}

/// The answer of a probe that only says yes or no: `Break(true)` when `done`, else `Continue(false)`.
pub fn held(done: bool) -> ControlFlow<bool, bool> {
    if done {
        ControlFlow::Break(true)
    } else {
        ControlFlow::Continue(false)
    }
}

/// The answer of a probe that carries what it saw: `Break(seen)` when `done`, else `Continue(seen)`.
pub fn seen<T>(seen: T, done: bool) -> ControlFlow<T, T> {
    if done {
        ControlFlow::Break(seen)
    } else {
        ControlFlow::Continue(seen)
    }
}
