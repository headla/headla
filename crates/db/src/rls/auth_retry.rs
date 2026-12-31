//! The retry when PostgreSQL reports a deadlock (SQLSTATE 40P01): of the `auth` function setup, and of the change of the decimal columns
//! of a collection (`repositories/model/decimals.rs`). Each retry waits first:
//! a pause that grows with the attempt and has a random part, so environments that deadlocked together do not meet
//! again on every retry (#728).

use std::hash::{BuildHasher, RandomState};
use std::time::Duration;

/// How often the work is tried again after a deadlock.
pub(super) const DEADLOCK_RETRIES: u32 = 3;

/// The fixed part of the pause before the first retry; it doubles with every further retry.
const FIRST_PAUSE_MS: u64 = 20;

fn is_deadlock(e: &sqlx::Error) -> bool {
    e.as_database_error()
        .and_then(|d| d.code())
        .is_some_and(|c| c == "40P01")
}

/// What follows a failed attempt: the number of the next attempt when the error is a deadlock and retries are left,
/// else the error itself.
pub(crate) fn after_failure(e: sqlx::Error, attempt: u32) -> Result<u32, sqlx::Error> {
    match e {
        e if is_deadlock(&e) && attempt < DEADLOCK_RETRIES => Ok(attempt + 1),
        e => Err(e),
    }
}

/// The pause before retry number `retry` (1 for the first): the fixed part, doubled per retry, plus up to as much
/// again taken from `random`.
fn pause_for(retry: u32, random: u64) -> Duration {
    let fixed = FIRST_PAUSE_MS << retry.saturating_sub(1).min(DEADLOCK_RETRIES);
    Duration::from_millis(fixed + random % (fixed + 1))
}

/// Wait before retry number `retry`. The random part comes from the standard library's per-process random hash keys,
/// which differ between processes and between calls.
pub(crate) async fn pause(retry: u32) {
    let random = RandomState::new().hash_one(retry);
    tokio::time::sleep(pause_for(retry, random)).await;
}

#[cfg(test)]
mod tests {
    use super::*;
    use sqlx::error::{DatabaseError, ErrorKind};
    use std::borrow::Cow;
    use std::fmt;

    #[derive(Debug)]
    struct Fake(&'static str);

    impl fmt::Display for Fake {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "fake {}", self.0)
        }
    }
    impl std::error::Error for Fake {}
    impl DatabaseError for Fake {
        fn message(&self) -> &str {
            "fake"
        }
        fn code(&self) -> Option<Cow<'_, str>> {
            Some(Cow::Borrowed(self.0))
        }
        fn as_error(&self) -> &(dyn std::error::Error + Send + Sync + 'static) {
            self
        }
        fn as_error_mut(&mut self) -> &mut (dyn std::error::Error + Send + Sync + 'static) {
            self
        }
        fn into_error(self: Box<Self>) -> Box<dyn std::error::Error + Send + Sync + 'static> {
            self
        }
        fn kind(&self) -> ErrorKind {
            ErrorKind::Other
        }
    }

    fn db_error(code: &'static str) -> sqlx::Error {
        sqlx::Error::Database(Box::new(Fake(code)))
    }

    #[test]
    fn only_sqlstate_40p01_is_a_deadlock() {
        assert!(is_deadlock(&db_error("40P01")));
        assert!(!is_deadlock(&db_error("23505")));
        assert!(!is_deadlock(&sqlx::Error::PoolTimedOut));
    }

    /// Feeds `code` errors to `after_failure` the way the loop does; stops at 50 attempts so a loop that never
    /// ends fails instead of hanging. Returns the attempts made and the code of the error that came back.
    fn run(code: &'static str) -> (u32, Option<String>) {
        let (mut calls, mut attempt) = (0, 0);
        loop {
            calls += 1;
            if calls >= 50 {
                return (calls, None);
            }
            match after_failure(db_error(code), attempt) {
                Ok(next) => attempt = next,
                Err(e) => {
                    return (
                        calls,
                        e.as_database_error()
                            .and_then(|d| d.code())
                            .map(|c| c.into_owned()),
                    )
                }
            }
        }
    }

    #[test]
    fn a_deadlock_is_retried_up_to_the_limit() {
        assert_eq!(after_failure(db_error("40P01"), 0).ok(), Some(1));
        assert_eq!(
            after_failure(db_error("40P01"), DEADLOCK_RETRIES - 1).ok(),
            Some(DEADLOCK_RETRIES)
        );
    }

    #[test]
    fn another_error_is_returned_at_once() {
        assert_eq!(run("23505"), (1, Some("23505".to_owned())));
    }

    #[test]
    fn the_deadlock_is_returned_after_the_last_retry() {
        assert_eq!(
            run("40P01"),
            (DEADLOCK_RETRIES + 1, Some("40P01".to_owned()))
        );
    }

    /// Issue #728: the fixed part is 20, 40 and 80 ms for the three retries, and the random part adds at most as much again.
    #[test]
    fn the_pause_grows_with_each_retry_and_has_a_bounded_random_part() {
        let ms = |retry, random| pause_for(retry, random).as_millis();
        assert_eq!([ms(1, 0), ms(2, 0), ms(3, 0)], [20, 40, 80]);
        assert_eq!([ms(1, 7), ms(2, 41), ms(3, 81)], [27, 40, 80]);
        assert_eq!([ms(1, 20), ms(2, 40), ms(3, 80)], [40, 80, 160]);
        assert!(ms(3, u64::MAX) <= 160);
    }

    /// Issue #728: for every retry and any random value, the pause is at least the fixed part (20 ms doubled per
    /// retry) and at most twice it. It never sleeps, so a broken bound fails at once instead of hanging the run.
    /// Closest test: `the_pause_grows_with_each_retry_and_has_a_bounded_random_part`, which pins worked examples with
    /// exact literals; this one sweeps every retry against the extreme random values, a different kind of check.
    #[test]
    fn every_pause_lies_between_the_fixed_part_and_twice_it() {
        for retry in 1..=DEADLOCK_RETRIES {
            let fixed = Duration::from_millis(20 << (retry - 1));
            for random in [0, 1, 12_345, u64::MAX] {
                let pause = pause_for(retry, random);
                assert!(
                    pause >= fixed && pause <= fixed * 2,
                    "retry {retry}, random {random}: {pause:?}"
                );
            }
        }
    }

    /// Issue #728: `pause` really waits at least the fixed part of its retry (20 ms, then 40 ms). Extends the cases of
    /// `the_pause_grows_with_each_retry_and_has_a_bounded_random_part`, which checks only the computed length.
    /// The wait is cut off after one second, so a pause far too long fails instead of hanging the test run.
    #[tokio::test]
    async fn pause_waits_at_least_the_fixed_part() {
        for (retry, at_least) in [(1, 20), (2, 40)] {
            let start = tokio::time::Instant::now();
            let waited = tokio::time::timeout(Duration::from_secs(1), pause(retry)).await;
            assert!(
                waited.is_ok(),
                "retry {retry} paused for more than a second"
            );
            assert!(
                start.elapsed() >= Duration::from_millis(at_least),
                "retry {retry} waited {:?}",
                start.elapsed()
            );
        }
    }

    /// Two environments that pause at the same moment draw different random parts.
    #[test]
    fn two_random_draws_differ() {
        let draws: std::collections::HashSet<u64> =
            (0..8).map(|_| RandomState::new().hash_one(1u32)).collect();
        assert!(draws.len() > 1);
    }
}
