//! The general rate limit of the API: how many requests one caller may make a minute, so a
//! signed-in client or a leaked API token cannot read everything or create rows at full speed
//! (OWASP ASVS 5.0.0 V2.4.1; OWASP Credential Stuffing Prevention Cheat Sheet, "Defense in
//! Depth"). It is separate from the sign-in limit in [`crate::auth`], which counts failures.
//!
//! A caller is a person (the `sub` of a valid access token), an API token, or an address. Reads
//! (`GET`, `HEAD`) and writes (every other method) are counted apart, with their own limits
//! ([`ApiLimits`]). The count is per fixed 60-second window: a counter in Redis that every
//! instance shares, or in memory when Redis is down. A refused request is
//! `429 TOO_MANY_ATTEMPTS` with `Retry-After` (RFC 6585, section 4) set to what is left of the
//! window. Requests whose address is not known share one counter with half the limit (issue #627).

use headla_cache::Cache;
use headla_core::{ApiError, ApiLimits, ApiResult};
use std::sync::Arc;

#[path = "api_limiter_memory.rs"]
mod memory;
use memory::Memory;

/// The length of a counting window, in seconds.
const WINDOW_SECS: u64 = 60;
/// The most counters kept in memory; the one unused for the longest time goes for a new one.
const MEMORY_KEYS: usize = 20_000;

/// Where "now" comes from (tests move it).
type Clock = Arc<dyn Fn() -> u64 + Send + Sync>;

pub struct ApiLimiter {
    cache: Arc<Cache>,
    limits: ApiLimits,
    /// The counters used when Redis is not there.
    memory: Memory,
    clock: Clock,
}

crate::opaque_debug!(ApiLimiter);

impl ApiLimiter {
    pub fn new(cache: Arc<Cache>, limits: ApiLimits) -> ApiLimiter {
        ApiLimiter::with_clock(cache, limits, Arc::new(crate::shared::clock::now_secs))
    }

    /// A limiter with its own clock, so tests can move to the next window.
    pub fn with_clock(cache: Arc<Cache>, limits: ApiLimits, clock: Clock) -> ApiLimiter {
        ApiLimiter {
            cache,
            limits,
            memory: Memory::new(MEMORY_KEYS),
            clock,
        }
    }

    pub fn limits(&self) -> ApiLimits {
        self.limits
    }

    /// Count one request against each of `keys` (`user:…`, `token:…`, `ip:…`) and refuse it
    /// when any of them is over the limit for a read or a write; the keys after that one are not
    /// counted. A limit of 0 means no limit.
    pub async fn check(&self, keys: &[String], write: bool) -> ApiResult<()> {
        let limit = self.limits.per_minute(write);
        if limit == 0 {
            return Ok(());
        }
        let now = (self.clock)();
        let window = now / WINDOW_SECS;
        let kind = if write { "w" } else { "r" };
        for key in keys {
            let name = format!("api:{kind}:{key}");
            let count = self.count(&name, window).await;
            if count > u64::from(self.limits.per_minute_of(key, write)) {
                let left = (window + 1) * WINDOW_SECS - now;
                return Err(ApiError::TooManyAttempts(left.max(1)));
            }
        }
        Ok(())
    }

    /// Add one to the counter of `name` in `window` and return it.
    async fn count(&self, name: &str, window: u64) -> u64 {
        let shared = format!("{name}:{window}");
        if let Some(n) = self.cache.count_up(&shared, WINDOW_SECS * 2).await {
            return u64::try_from(n).unwrap_or(u64::MAX);
        }
        u64::from(self.memory.count_up(name, window))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use headla_core::UNKNOWN_ADDRESS_KEY;
    use std::sync::atomic::{AtomicU64, Ordering};

    fn limiter(reads: u32, writes: u32) -> (ApiLimiter, Arc<AtomicU64>) {
        let cache = Arc::new(Cache::new("redis://127.0.0.1:1", "headla:test:api:"));
        let now = Arc::new(AtomicU64::new(6_000));
        let clock = now.clone();
        let limits = ApiLimits {
            reads_per_minute: reads,
            writes_per_minute: writes,
            ..ApiLimits::default()
        };
        let l = ApiLimiter::with_clock(
            cache,
            limits,
            Arc::new(move || clock.load(Ordering::SeqCst)),
        );
        (l, now)
    }

    fn who(s: &str) -> Vec<String> {
        vec![s.to_string()]
    }

    #[tokio::test]
    async fn a_caller_over_the_limit_is_refused_with_the_time_left_in_the_window() {
        let (l, now) = limiter(3, 1);
        now.store(6_000 + 15, Ordering::SeqCst);
        for _ in 0..3 {
            assert!(l.check(&who("user:ann"), false).await.is_ok());
        }
        let refused = l.check(&who("user:ann"), false).await;
        assert!(
            matches!(refused, Err(ApiError::TooManyAttempts(45))),
            "{refused:?}"
        );
        // Somebody else has their own count.
        assert!(l.check(&who("user:bob"), false).await.is_ok());
    }

    #[tokio::test]
    async fn the_count_starts_again_in_the_next_window() {
        let (l, now) = limiter(1, 1);
        assert!(l.check(&who("ip:10.0.0.1"), false).await.is_ok());
        assert!(l.check(&who("ip:10.0.0.1"), false).await.is_err());
        now.store(6_060, Ordering::SeqCst);
        assert!(l.check(&who("ip:10.0.0.1"), false).await.is_ok());
    }

    #[tokio::test]
    async fn writes_are_counted_apart_and_have_their_own_limit() {
        let (l, _) = limiter(5, 2);
        for _ in 0..2 {
            assert!(l.check(&who("user:ann"), true).await.is_ok());
        }
        assert!(l.check(&who("user:ann"), true).await.is_err());
        assert!(
            l.check(&who("user:ann"), false).await.is_ok(),
            "reads are not used up by writes"
        );
    }

    #[tokio::test]
    async fn every_key_of_a_request_counts_and_any_can_refuse() {
        let (l, _) = limiter(2, 2);
        let both = vec!["token:abc".to_string(), "ip:10.0.0.1".to_string()];
        assert!(l.check(&both, false).await.is_ok());
        // The same address with another token has used one of its own two.
        let other = vec!["token:def".to_string(), "ip:10.0.0.1".to_string()];
        assert!(l.check(&other, false).await.is_ok());
        assert!(
            l.check(&other, false).await.is_err(),
            "the address is used up"
        );
    }

    #[tokio::test]
    async fn the_memory_counters_never_grow_past_their_cap() {
        let (mut l, _) = limiter(5, 5);
        l.memory = Memory::new(10);
        for i in 0..100 {
            assert!(l
                .check(&who(&format!("ip:10.0.0.{i}")), false)
                .await
                .is_ok());
        }
        let held = l.memory.held();
        assert!(held <= 10, "{held} keys held");
    }

    /// Issue #1864: a flood of new names forgets the counters that nobody used for the longest time, never one that is in
    /// use. Closest test: the one above, whose names each come once, so it cannot show which of them stay.
    #[tokio::test]
    async fn a_flood_of_made_up_tokens_does_not_reset_the_counter_of_an_address() {
        let (mut l, _) = limiter(3, 3);
        l.memory = Memory::new(10);
        let refused = |r: ApiResult<()>| matches!(r, Err(ApiError::TooManyAttempts(60)));
        for _ in 0..3 {
            assert!(l.check(&who("ip:10.0.0.1"), false).await.is_ok());
        }
        // One address makes up tokens: it is refused after three, so nobody else's counter goes.
        for i in 0..100 {
            let made_up = vec!["ip:10.0.0.2".to_string(), format!("token:{i}")];
            assert_eq!(refused(l.check(&made_up, false).await), i >= 3, "token {i}");
        }
        assert!(refused(l.check(&who("ip:10.0.0.1"), false).await));
        // A flood from as many addresses as tokens: an address that goes on asking stays refused.
        for i in 0..100 {
            let made_up = vec![format!("ip:10.0.1.{i}"), format!("token:other {i}")];
            assert!(l.check(&made_up, false).await.is_ok());
            assert!(refused(l.check(&who("ip:10.0.0.1"), false).await), "{i}");
        }
    }

    #[tokio::test]
    async fn requests_without_a_known_address_share_half_the_limit() {
        let (l, _) = limiter(4, 4);
        let unknown = who(UNKNOWN_ADDRESS_KEY);
        for _ in 0..2 {
            assert!(l.check(&unknown, false).await.is_ok());
        }
        assert!(l.check(&unknown, false).await.is_err(), "half of 4");
        for _ in 0..4 {
            assert!(l.check(&who("ip:10.0.0.1"), false).await.is_ok());
        }
    }

    #[tokio::test]
    async fn a_limit_of_zero_is_no_limit() {
        let (l, _) = limiter(0, 0);
        for _ in 0..50 {
            assert!(l.check(&who("ip:1"), true).await.is_ok());
        }
    }
}
