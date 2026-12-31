//! Redis cache for item reads and the schema snapshot.
//!
//! Every key includes a generation number kept in Redis. Any write bumps the
//! generation, so all older entries stop being used and expire on their own.
//! When Redis is down, every call is a miss and Headla reads PostgreSQL directly.

mod client;
mod counters;
mod invalidate;
mod keys;
mod outage;

pub use counters::Counted;

use redis::aio::ConnectionManager;
use std::sync::atomic::{AtomicBool, AtomicU64};
use std::sync::Mutex;
use std::time::Instant;

/// Default connection string (overridden by REDIS_URL).
pub const DEFAULT_REDIS_URL: &str = "redis://127.0.0.1:6379";
/// How long cached item reads live in Redis (seconds).
pub const CACHE_TTL_SECS: u64 = 60;
/// How long the schema snapshot stays in Redis (seconds).
pub const SNAPSHOT_TTL_SECS: u64 = 300;

#[derive(Default, Debug)]
pub struct Stats {
    pub hits: AtomicU64,
    pub misses: AtomicU64,
    pub errors: AtomicU64,
    pub invalidations: AtomicU64,
}

/// `rediss://` builds its rustls config from the process's provider; install aws-lc-rs (the one provider of the
/// binary, issue #951) once, so X25519MLKEM768 is offered first and the choice never depends on what else is linked.
fn use_aws_lc_rs_for_tls() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        // Err means a provider is installed already (the server installs the same one at start), which is fine.
        let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();
    });
}

pub struct Cache {
    client: Option<redis::Client>,
    conn: Mutex<Option<ConnectionManager>>,
    last_attempt: Mutex<Option<Instant>>,
    /// A write happened while Redis was unreachable: bump the generation first thing.
    dirty: AtomicBool,
    /// Redis is down and the outage was logged (`sys_connect_fail`): the next success logs the recovery.
    down: AtomicBool,
    /// How long it waits for Redis.
    waits: client::Waits,
    pub prefix: String,
    pub stats: Stats,
}

impl std::fmt::Debug for Cache {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Cache").finish_non_exhaustive()
    }
}

impl Cache {
    /// A cache that has no Redis at all, for tests that want every read to be a miss without the
    /// outage (`sys_connect_fail`) being logged: nothing is ever tried, so nothing fails.
    pub fn without_redis(prefix: &str) -> Cache {
        Cache {
            client: None,
            ..Cache::new(crate::DEFAULT_REDIS_URL, prefix)
        }
    }

    /// This cache, waiting ten seconds for Redis, for tests that show something about it: on a busy machine a connection or an answer can
    /// take longer than [`client::USUAL`] allows, and the cache then counts in memory for a while, as in an outage (issue #501).
    pub fn patient(self) -> Cache {
        Cache {
            waits: client::PATIENT,
            ..self
        }
    }

    /// A cache on `url` whose keys all start with `prefix`. Never fails: a bad URL
    /// or an unreachable server only means every read is a miss.
    pub fn new(url: &str, prefix: &str) -> Cache {
        use_aws_lc_rs_for_tls();
        Cache {
            client: redis::Client::open(url).ok(),
            conn: Mutex::new(None),
            last_attempt: Mutex::new(None),
            dirty: AtomicBool::new(false),
            down: AtomicBool::new(false),
            waits: client::USUAL,
            prefix: prefix.to_string(),
            stats: Stats::default(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_and_tls_redis_addresses_are_accepted() {
        for url in [
            "redis://127.0.0.1:6379",
            "rediss://cache.example.com:6380",
            "rediss://user:secret@cache.example.com:6380/0",
        ] {
            assert!(Cache::new(url, "headla:t:").client.is_some(), "{url}");
        }
        assert!(Cache::new("http://nope", "headla:t:").client.is_none());
        // `rediss://` uses the process's provider: aws-lc-rs, X25519MLKEM768 offered first (issue #951).
        let provider = rustls::crypto::CryptoProvider::get_default().unwrap();
        let first = provider.kx_groups.first().map(|g| g.name());
        assert_eq!(first, Some(rustls::NamedGroup::X25519MLKEM768));
    }

    #[tokio::test]
    async fn an_unreachable_tls_redis_is_just_a_miss() {
        let cache = Cache::new("rediss://127.0.0.1:1", "headla:t:");
        assert!(!cache.is_up().await);
        assert_eq!(cache.get("k").await, None);
    }
}
