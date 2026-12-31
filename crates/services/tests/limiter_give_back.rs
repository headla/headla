//! A taken attempt given back late, or disarmed, on both stores (issue #831, the review of issue #749).
//!
//! Closest tests: `crates/services/tests/limiter_take.rs`. Its file is near the length limit, so these tests live here and
//! share its helpers (`limiter_common`).

mod limiter_common;

use headla_core::{Backoff, PER_IP};
use headla_services::auth::Counter;
use headla_testkit::with_env;
use limiter_common::{both, refused};
use std::time::Duration;

/// Two free tries, then a lock of a minute.
const QUICK: Backoff = Backoff {
    free: 2,
    base_secs: 60,
    max_secs: 60,
};

/// A try given back late must not take a count off a counter that started again meanwhile: its failure memory ran out, or
/// a right answer cleared it. Closest test: `only_a_kept_try_renews_the_failure_memory` in `limiter_take.rs`, which also
/// runs out a short failure memory; it gives back only tries taken after the memory ran out, and is at the length limit.
#[tokio::test]
async fn a_late_give_back_leaves_a_counter_that_started_again_alone() {
    with_env(false, |env| async move {
        for (store, l) in both(&env.cache).await {
            let ran_out = Counter::person("late", "u5")
                .with_policy(QUICK)
                .with_memory(1);
            let old = l.take(&ran_out).await;
            tokio::time::sleep(Duration::from_millis(1_300)).await;
            let newer = l.take(&ran_out).await;
            l.keep(newer).await;
            l.give_back(old).await;
            let second = l.take(&ran_out).await;
            assert!(second.is_ok(), "{store}: {:?}", second.err());
            l.keep(second).await;
            assert!(
                refused(&l.take(&ran_out).await, 60),
                "{store}: the newer try still counts after the old one came back"
            );
            let cleared = Counter::person("late", "u6").with_policy(QUICK);
            let old = l.take(&cleared).await;
            l.succeeded_in("late", "u6").await;
            let newer = l.take(&cleared).await;
            l.keep(newer).await;
            drop(old);
            tokio::time::sleep(Duration::from_millis(300)).await;
            let second = l.take(&cleared).await;
            assert!(second.is_ok(), "{store}: {:?}", second.err());
            l.keep(second).await;
            assert!(
                refused(&l.take(&cleared).await, 60),
                "{store}: a try dropped after a clear leaves the new count alone"
            );
        }
    })
    .await;
}

/// A disarmed try is forgotten without touching the store: it stays counted, and dropping it gives nothing back (a right
/// answer disarms its try after it cleared the person). Closest test: `a_dropped_try_counts_nothing_and_lifts_the_lock_it_set`
/// in `limiter_take.rs`, which shows the give-back of a dropped try; a disarmed one must make none, so the end differs.
#[tokio::test]
async fn a_disarmed_try_stays_counted_and_keeps_its_lock() {
    with_env(false, |env| async move {
        for (store, l) in both(&env.cache).await {
            let address = Counter::address("disarmed", "10.0.0.5");
            for i in 0..PER_IP.free {
                let taken = l.take(&address).await;
                let taken = taken.unwrap_or_else(|e| panic!("{store} {i}: {e:?}"));
                taken.disarm();
            }
            tokio::time::sleep(Duration::from_millis(300)).await;
            assert!(
                refused(&l.take(&address).await, 60),
                "{store}: the disarmed tries still hold the lock"
            );
        }
    })
    .await;
}
