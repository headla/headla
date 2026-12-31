//! The edge of a test server: trusted proxies and rate limits on a clock that stands still, and a peer address.

use super::{Services, Via};
use headla_api::Edge;
use headla_core::{ApiLimits, TrustedProxies};
use headla_services::ApiLimiter;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

/// An edge that trusts `proxies` and allows `reads` and `writes` a minute, on a clock that stands
/// still at `now` seconds, so a test never meets the end of a window by accident.
pub fn edge(s: &Services, proxies: &str, (reads, writes): (u32, u32), now: u64) -> Edge {
    let clock = Arc::new(AtomicU64::new(now));
    let limits = ApiLimits {
        reads_per_minute: reads,
        writes_per_minute: writes,
        ..ApiLimits::default()
    };
    Edge {
        proxies: Arc::new(TrustedProxies::parse(proxies).unwrap_or_default()),
        told: Arc::default(),
        limiter: Arc::new(ApiLimiter::with_clock(
            s.ctx.cache.clone(),
            limits,
            Arc::new(move || clock.load(Ordering::SeqCst)),
        )),
        tls: false,
        max_limit: headla_core::MaxLimit::default(),
        origins: Arc::default(),
        read_limits: Default::default(),
        holds: Default::default(),
    }
}

/// Requests through `edge` from the peer address `peer` (`host:port`).
pub fn via(edge: &Edge, peer: &'static str) -> Via {
    Via {
        edge: Some(edge.clone()),
        peer: Some(peer),
    }
}

/// Services of `env` that count on its Redis, as `env.services` does, but shared like the offline ones (issue #749: rate
/// limits are shown on both stores). Redis must answer: a "redis" run whose cache fell back to memory would pass without
/// showing anything about Redis (issue #831).
pub async fn on_redis(env: &headla_testkit::Env) -> Services {
    assert!(env.cache.is_up().await, "this test needs Redis (REDIS_URL)");
    let outbox = Arc::new(headla_mail::JobOutbox::new(
        env.repos.outbox.clone(),
        env.mailer.clone(),
    ));
    Arc::new(headla_services::Services::new(
        env.repos.clone(),
        env.cache.clone(),
        headla_testkit::SECRET.to_vec(),
        outbox,
        headla_testkit::PUBLIC_URL.into(),
    ))
}

/// The services of `env` on each store, named: on its Redis ([`on_redis`]) and on memory alone.
pub async fn on_both_stores(env: &headla_testkit::Env) -> [(&'static str, Services); 2] {
    [
        ("redis", on_redis(env).await),
        ("memory", Arc::new(env.offline_services())),
    ]
}

/// Requests through `edge` from a connection with no peer address.
pub fn without_address(edge: &Edge) -> Via {
    Via {
        edge: Some(edge.clone()),
        peer: None,
    }
}
