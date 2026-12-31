//! Shared by the limiter tests that run each rule on both stores, Redis and memory (issue #749 and its review, #831).

use headla_cache::Cache;
use headla_core::ApiError;
use headla_services::auth::Limiter;
use std::sync::Arc;

/// A limiter on Redis and one on memory alone. Redis must answer: a "redis" run whose cache fell back to memory would pass
/// without showing anything about Redis (review of issue #749).
pub async fn both(cache: &Arc<Cache>) -> [(&'static str, Limiter); 2] {
    assert!(cache.is_up().await, "these tests need Redis (REDIS_URL)");
    let memory = Arc::new(Cache::without_redis("headla:it:take:"));
    [
        ("redis", Limiter::new(cache.clone())),
        ("memory", Limiter::new(memory)),
    ]
}

/// The answer is "too many attempts", with a wait from 1 to `most` seconds.
pub fn refused<T>(r: &Result<T, ApiError>, most: u64) -> bool {
    matches!(r, Err(ApiError::TooManyAttempts(s)) if (1..=most).contains(s))
}
