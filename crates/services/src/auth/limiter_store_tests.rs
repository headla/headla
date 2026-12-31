//! The limiter's two stores (Redis and memory) under one counter, issue #753: a cleared counter is cleared in both, so
//! failures counted in memory while Redis was down do not come back.
//!
//! Split from `limiter_tests.rs` (beside `a_success_clears_only_the_person_and_the_address_keeps_its_count`, its closest
//! test) only to keep that file under 300 lines.

use super::*;

/// Issue #753. Closest test: `a_success_clears_only_the_person_and_the_address_keeps_its_count`, which keeps Redis down the
/// whole time; this one needs the store to change under the limiter (down, back, down again), so it swaps the cache.
/// Its keys are removed even when an assert fails (issue #876).
#[tokio::test]
async fn a_success_after_redis_comes_back_clears_the_failures_counted_in_memory() {
    headla_testkit::cache_prefix::with_cache_prefix("limit753", |up| async move {
        let mut l = limiter(1000);
        let down = l.cache.clone();
        assert!(up.is_up().await, "this test needs Redis (REDIS_URL)");
        for _ in 0..=PER_EMAIL.free {
            l.failed_in("pending", "10.0.0.1", "u1").await;
        }
        assert!(
            l.check_person("pending", "u1").await.is_err(),
            "locked in memory"
        );
        l.cache = up;
        l.succeeded_in("pending", "u1").await;
        assert!(l.check_person("pending", "u1").await.is_ok());
        l.cache = down;
        assert!(
            l.check_person("pending", "u1").await.is_ok(),
            "the memory was cleared too"
        );
    })
    .await;
}
