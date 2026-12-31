//! A throwaway Redis key prefix for a test that needs a live cache but no whole environment (issue #876): the keys
//! under it are removed afterwards, also when the test fails, like [`crate::with_env`] does for its prefix.

use crate::{redis_url, unique_schema};
use futures::FutureExt;
use headla_cache::Cache;
use std::future::Future;
use std::panic::AssertUnwindSafe;
use std::sync::Arc;

/// Run `body` with a cache on a prefix no other test uses (`headla:test:<tag>:<unique>:`) and delete every key under it
/// afterwards, also when `body` panics; the panic then goes on to fail the test.
pub async fn with_cache_prefix<F, Fut>(tag: &str, body: F)
where
    F: FnOnce(Arc<Cache>) -> Fut,
    Fut: Future<Output = ()>,
{
    let prefix = format!("headla:test:{tag}:{}:", unique_schema());
    let cache = Arc::new(Cache::new(&redis_url(), &prefix).patient());
    let outcome = AssertUnwindSafe(body(cache.clone())).catch_unwind().await;
    cache.clear_prefix().await;
    if let Err(p) = outcome {
        std::panic::resume_unwind(p);
    }
}

#[cfg(test)]
#[path = "cache_prefix_tests.rs"]
mod tests;
