//! Retries with exponential backoff and jitter. The waiting arithmetic is `Backoff`; the
//! rest is a policy for the queue library's retry layer (tower): it decides, from
//! the job's own maximum, whether another run follows a failure and after how long.

use crate::{Envelope, Registry};
use apalis::prelude::{BoxDynError, Task};
use apalis_core::error::AbortError;
use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::sync::Arc;
use std::time::Duration;
use tower::retry::Policy;

/// The wait after the first failed run.
const FIRST_WAIT: Duration = Duration::from_secs(5);
/// The longest wait before a job runs again.
const LONGEST_WAIT: Duration = Duration::from_secs(300);

/// How long to wait before the next run: `base`, then twice as long each time, at most `max`
/// (`delay`); the wait actually used is somewhere between half of that and all of it
/// (`jittered`), so many jobs that failed together do not all come back at the same moment.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Backoff {
    pub base: Duration,
    pub max: Duration,
}

impl Default for Backoff {
    /// 5 seconds, 10, 20, 40, … up to 5 minutes.
    fn default() -> Backoff {
        Backoff {
            base: FIRST_WAIT,
            max: LONGEST_WAIT,
        }
    }
}

impl Backoff {
    /// The wait after the `attempt`-th run failed (the first run is attempt 1).
    pub fn delay(&self, attempt: u32) -> Duration {
        let doublings = attempt.saturating_sub(1).min(32);
        self.base
            .saturating_mul(2u32.saturating_pow(doublings))
            .min(self.max)
    }

    /// The wait with "equal jitter": half of `delay(attempt)` plus a random share of the other
    /// half. `unit` is a number from 0.0 to 1.0 (anything else is clamped); 0.0 gives the
    /// shortest wait, 1.0 the full `delay`.
    pub fn jittered(&self, attempt: u32, unit: f64) -> Duration {
        let full = self.delay(attempt);
        let unit = if unit.is_finite() {
            unit.clamp(0.0, 1.0)
        } else {
            1.0
        };
        full / 2 + (full / 2).mul_f64(unit)
    }
}

/// A random number from 0.0 up to (not including) 1.0. Not for secrets: the standard library's
/// randomly keyed hasher is plenty to spread retries out.
pub fn random_unit() -> f64 {
    let bits = RandomState::new().build_hasher().finish() >> 11;
    bits as f64 / (1u64 << 53) as f64
}

/// Whether a failed run is followed by another: the attempts are not used up,
/// the error is not fatal and the worker is not stopping.
pub fn should_retry(attempt: u32, max_attempts: u32, fatal: bool, stopping: bool) -> bool {
    !fatal && !stopping && attempt < max_attempts
}

/// The retry layer's policy: the job's own maximum, backoff between the runs.
#[derive(Clone, Debug)]
pub struct JobRetry {
    registry: Arc<Registry>,
    backoff: Backoff,
}

impl JobRetry {
    pub fn new(registry: Arc<Registry>, backoff: Backoff) -> JobRetry {
        JobRetry { registry, backoff }
    }
}

impl<Res> Policy<Task<Envelope>, Res, BoxDynError> for JobRetry {
    type Future = tokio::time::Sleep;

    fn retry(
        &mut self,
        req: &mut Task<Envelope>,
        result: &mut Result<Res, BoxDynError>,
    ) -> Option<Self::Future> {
        let Err(err) = result else { return None };
        let stopping = req
            .data()
            .get::<apalis::prelude::WorkerContext>()
            .is_none_or(|w| w.is_shutting_down());
        let fatal = err.downcast_ref::<AbortError>().is_some();
        let max = self.registry.max_attempts(&req.args.name).unwrap_or(1);
        let attempt = u32::try_from(req.attempt()).unwrap_or(u32::MAX);
        should_retry(attempt, max, fatal, stopping)
            .then(|| tokio::time::sleep(self.backoff.jittered(attempt, random_unit())))
    }

    fn clone_request(&mut self, req: &Task<Envelope>) -> Option<Task<Envelope>> {
        Some(req.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECS: fn(u64) -> Duration = Duration::from_secs;

    #[test]
    fn the_wait_doubles_and_stops_at_the_maximum() {
        let b = Backoff::default();
        let waits: Vec<Duration> = (1..=8).map(|a| b.delay(a)).collect();
        assert_eq!(waits, [5, 10, 20, 40, 80, 160, 300, 300].map(SECS).to_vec());
    }

    #[test]
    fn the_wait_never_overflows_or_shrinks() {
        let b = Backoff {
            base: SECS(1),
            max: SECS(3600),
        };
        let mut last = Duration::ZERO;
        for attempt in [0, 1, 2, 10, 31, 32, 33, 1000, u32::MAX] {
            let d = b.delay(attempt);
            assert!(d >= last && d <= b.max, "attempt {attempt}: {d:?}");
            last = d;
        }
        assert_eq!(b.delay(0), SECS(1), "attempt 0 counts as the first");
    }

    #[test]
    fn the_wait_has_jitter_between_half_and_all_of_the_backoff() {
        // Exponential backoff with jitter ("Exponential Backoff And Jitter", AWS Architecture
        // Blog, 2015): the cap grows by doubling, the wait is spread below it.
        let b = Backoff::default();
        for attempt in 1..=8 {
            let full = b.delay(attempt);
            assert_eq!(b.jittered(attempt, 0.0), full / 2, "attempt {attempt}");
            assert_eq!(b.jittered(attempt, 1.0), full, "attempt {attempt}");
            let mid = b.jittered(attempt, 0.5);
            assert!(mid > full / 2 && mid < full, "attempt {attempt}: {mid:?}");
        }
        assert_eq!(
            b.jittered(1, f64::NAN),
            b.delay(1),
            "a bad number means no jitter"
        );
        assert_eq!(b.jittered(1, -3.0), b.delay(1) / 2);
        assert_eq!(b.jittered(1, 9.0), b.delay(1));
    }

    #[test]
    fn random_waits_differ_and_stay_inside_the_bounds() {
        let b = Backoff::default();
        let waits: Vec<Duration> = (0..64).map(|_| b.jittered(3, random_unit())).collect();
        assert!(waits
            .iter()
            .all(|w| *w >= b.delay(3) / 2 && *w <= b.delay(3)));
        let mut distinct = waits.clone();
        distinct.sort();
        distinct.dedup();
        assert!(
            distinct.len() > 32,
            "only {} different waits in 64",
            distinct.len()
        );
        let units: Vec<f64> = (0..256).map(|_| random_unit()).collect();
        assert!(units.iter().all(|u| (0.0..1.0).contains(u)));
    }

    #[test]
    fn a_failure_is_retried_until_the_attempts_are_used_up() {
        // max_attempts = 3: runs 1 and 2 are followed by another, run 3 is the last.
        assert!(should_retry(1, 3, false, false));
        assert!(should_retry(2, 3, false, false));
        assert!(!should_retry(3, 3, false, false));
        assert!(
            !should_retry(1, 1, false, false),
            "one attempt means no retry"
        );
    }

    #[test]
    fn a_fatal_error_or_a_stopping_worker_is_never_retried() {
        assert!(!should_retry(1, 5, true, false));
        assert!(!should_retry(1, 5, false, true));
    }
}
