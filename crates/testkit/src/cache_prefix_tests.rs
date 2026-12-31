//! Tests of `with_cache_prefix`, issue #876.

use super::*;
use std::sync::Mutex;

/// Issue #876. Closest test: `a_waiter_without_a_lock_in_this_database_is_counted_as_another_lock` in `wait_tests.rs`,
/// whose `with_role` cleans up after a panic too; it cleans a database role, while this one needs a Redis key and a
/// body that fails on purpose, which that test must never do.
#[tokio::test]
async fn the_keys_of_a_failed_test_are_removed_and_the_failure_goes_on() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let kept: Mutex<Option<(Arc<Cache>, String)>> = Mutex::new(None);
    let run = with_cache_prefix("cache876", |cache| async {
        assert!(cache.is_up().await, "this test needs Redis (REDIS_URL)");
        let key = cache.key(0, "probe", "one");
        cache.set(&key, "written", 60).await;
        assert_eq!(cache.get(&key).await.as_deref(), Some("written"));
        if let Ok(mut k) = kept.lock() {
            *k = Some((cache, key));
        }
        panic!("the test fails on purpose");
    });
    let outcome = AssertUnwindSafe(run).catch_unwind().await;
    assert!(outcome.is_err(), "the failure reaches the test");
    let Some((cache, key)) = kept.lock().ok().and_then(|mut k| k.take()) else {
        panic!("the body never ran");
    };
    assert_eq!(cache.get(&key).await, None, "the key was removed");
}
