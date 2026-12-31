//! `Limiter::take` on both stores, Redis and memory (issue #749): an attempt is counted and checked in one step before
//! the secret is looked at, so a burst gets no more tries than a run one after another.
//!
//! Closest tests: the limiter tests in `crates/services/src/auth/limiter_tests.rs`. They run on the memory store only
//! (a unit test cannot reach the test Redis of `headla_testkit`, which depends on this crate), and `take` must be shown
//! on Redis too, so these tests live here and run each rule on both stores.

mod limiter_common;

use headla_core::{Backoff, PER_EMAIL, PER_IP};
use headla_services::auth::Counter;
use headla_testkit::wait::together;
use headla_testkit::with_env;
use limiter_common::{both, refused};
use std::time::Duration;

#[tokio::test]
async fn a_burst_gets_the_free_tries_and_no_more() {
    with_env(false, |env| async move {
        assert!(env.cache.is_up().await, "this test needs Redis (REDIS_URL)");
        for (store, l) in both(&env.cache).await {
            let address = Counter::address("burst", "10.0.0.1");
            let answers = together((0..50).map(|_| l.take(&address))).await;
            let through = answers.iter().filter(|a| a.is_ok()).count();
            assert_eq!(through, PER_IP.free as usize, "{store}");
            assert!(
                answers.iter().all(|a| a.is_ok() || refused(a, 60)),
                "{store}"
            );
            assert!(
                refused(&l.check_address("burst", "10.0.0.1").await, 60),
                "{store}: kept tries lock"
            );
            let person = Counter::person("burst", "u1");
            let answers = together((0..20).map(|_| l.take(&person))).await;
            let through = answers.iter().filter(|a| a.is_ok()).count();
            assert_eq!(through, PER_EMAIL.free as usize, "{store}");
            assert!(refused(&l.check_person("burst", "u1").await, 60), "{store}");
            l.succeeded_in("burst", "u1").await;
            assert!(
                l.take(&person).await.is_ok(),
                "{store}: a right answer clears the person"
            );
        }
    })
    .await;
}

#[tokio::test]
async fn a_given_back_try_counts_nothing_and_lifts_the_lock_it_set() {
    with_env(false, |env| async move {
        for (store, l) in both(&env.cache).await {
            let address = Counter::address("back", "10.0.0.2");
            let mut held = Vec::new();
            for i in 0..PER_IP.free {
                held.push(
                    l.take(&address)
                        .await
                        .unwrap_or_else(|e| panic!("{store} {i}: {e:?}")),
                );
            }
            assert!(
                refused(&l.take(&address).await, 60),
                "{store}: the last one holds the lock"
            );
            let locker = held.pop().unwrap_or_else(|| panic!("{store}: none held"));
            l.give_back([held.remove(0)]).await;
            assert!(
                refused(&l.check_address("back", "10.0.0.2").await, 60),
                "{store}: a try that set no lock lifts none"
            );
            l.give_back([locker]).await;
            assert!(
                l.check_address("back", "10.0.0.2").await.is_ok(),
                "{store}: the try that set the lock lifts it"
            );
            l.give_back(held).await;
            assert!(
                l.check_address("back", "10.0.0.2").await.is_ok(),
                "{store}: lock lifted"
            );
            for i in 0..PER_IP.free {
                let t = l.take(&address).await;
                assert!(t.is_ok(), "{store}: nothing counted, try {i}");
                l.keep(t).await;
            }
            assert!(
                refused(&l.take(&address).await, 60),
                "{store}: kept tries count"
            );
            assert!(
                l.take(&Counter::address("back", "10.0.0.3")).await.is_ok(),
                "{store}"
            );
        }
    })
    .await;
}

#[tokio::test]
async fn a_lock_ends_on_time_and_the_next_kept_try_doubles_it() {
    with_env(false, |env| async move {
        let quick = Backoff {
            free: 2,
            base_secs: 1,
            max_secs: 8,
        };
        for (store, l) in both(&env.cache).await {
            let counter = Counter::person("expiry", "u2").with_policy(quick);
            for _ in 0..quick.free {
                let kept = l.take(&counter).await;
                l.keep(kept).await;
            }
            assert!(
                refused(&l.take(&counter).await, 1),
                "{store}: locked for the first second"
            );
            tokio::time::sleep(Duration::from_millis(1_300)).await;
            let after = l.take(&counter).await;
            assert!(after.is_ok(), "{store}: the lock ended: {:?}", after.err());
            l.keep(after).await;
            assert!(
                refused(&l.take(&counter).await, 2),
                "{store}: two seconds now"
            );
            tokio::time::sleep(Duration::from_millis(1_300)).await;
            assert!(
                refused(&l.take(&counter).await, 1),
                "{store}: still the second second"
            );
        }
    })
    .await;
}

/// Review of issue #749. Closest test: `a_lock_ends_on_time_and_the_next_kept_try_doubles_it` above, which also waits on a short
/// clock; its counter is locked for the whole run, and the failure memory needs a counter that stays under its free number.
#[tokio::test]
async fn only_a_kept_try_renews_the_failure_memory() {
    with_env(false, |env| async move {
        let quick = Backoff {
            free: 3,
            base_secs: 60,
            max_secs: 60,
        };
        for (store, l) in both(&env.cache).await {
            let given = Counter::person("memory", "u3")
                .with_policy(quick)
                .with_memory(2);
            let kept = Counter::person("memory", "u4")
                .with_policy(quick)
                .with_memory(2);
            for c in [&given, &kept] {
                let first = l.take(c).await.unwrap_or_else(|e| panic!("{store}: {e:?}"));
                l.keep([first]).await;
            }
            tokio::time::sleep(Duration::from_millis(1_200)).await;
            let back = l
                .take(&given)
                .await
                .unwrap_or_else(|e| panic!("{store}: {e:?}"));
            l.give_back([back]).await;
            let more = l
                .take(&kept)
                .await
                .unwrap_or_else(|e| panic!("{store}: {e:?}"));
            l.keep([more]).await;
            tokio::time::sleep(Duration::from_millis(1_100)).await;
            for i in 0..quick.free {
                let t = l.take(&given).await;
                assert!(
                    t.is_ok(),
                    "{store}: the old failure is forgotten, try {i}: {:?}",
                    t.err()
                );
                l.keep(t).await;
            }
            let third = l.take(&kept).await;
            assert!(third.is_ok(), "{store}: {:?}", third.err());
            assert!(
                refused(&l.take(&kept).await, 60),
                "{store}: a kept try keeps the failures before it"
            );
        }
    })
    .await;
}

/// Review of issue #749: a client that disconnects during the look-up drops its taken tries, and a dropped try counts nothing,
/// the one that set the lock included. Closest test: `a_given_back_try_counts_nothing_and_lifts_the_lock_it_set` above, which
/// gives tries back by hand; it is at the function length limit, and on Redis a dropped try is given back a moment later, by
/// a task of its own, so this test waits for the lock to lift.
#[tokio::test]
async fn a_dropped_try_counts_nothing_and_lifts_the_lock_it_set() {
    with_env(false, |env| async move {
        for (store, l) in both(&env.cache).await {
            let address = Counter::address("dropped", "10.0.0.4");
            let mut held = Vec::new();
            for _ in 0..PER_IP.free {
                held.push(l.take(&address).await);
            }
            assert!(held.iter().all(Result::is_ok), "{store}: {held:?}");
            assert!(refused(&l.take(&address).await, 60), "{store}: locked");
            drop(held);
            let mut waited = 0;
            while l.check_address("dropped", "10.0.0.4").await.is_err() && waited < 100 {
                tokio::time::sleep(Duration::from_millis(20)).await;
                waited += 1;
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
            let mut again = Vec::new();
            for i in 0..PER_IP.free {
                let t = l.take(&address).await;
                assert!(
                    t.is_ok(),
                    "{store}: nothing was counted, try {i}: {:?}",
                    t.err()
                );
                again.push(t);
            }
            assert!(
                refused(&l.take(&address).await, 60),
                "{store}: still a limit"
            );
        }
    })
    .await;
}
