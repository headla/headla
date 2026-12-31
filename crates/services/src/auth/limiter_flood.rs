//! The flood guard of the sign-in rate limit: how many attempts one client address may make a minute, in the memory of this instance.
//!
//! It holds one entry per address. An address that has been quiet long enough counts as a new one, so its entry says nothing any more:
//! such entries are swept out while new checks come in (issue #2070). A sweep walks through all entries, so the next one waits until
//! as many checks have come as entries were left, and at least [`SWEEP_AFTER`]. A flood from ever new addresses therefore holds the
//! addresses of its last seconds and at most as many again (or that many checks), and a sweep costs each check a look or two at an entry.

use governor::clock::{Clock, DefaultClock};
use governor::middleware::NoOpMiddleware;
use governor::state::keyed::DashMapStateStore;
use governor::{Quota, RateLimiter};
use headla_core::address_key;
use std::num::NonZeroU32;
use std::sync::atomic::{AtomicI64, Ordering};

/// The fewest checks between two sweeps.
const SWEEP_AFTER: i64 = 1024;

pub(super) struct Flood<C: Clock = DefaultClock> {
    clock: C,
    addresses: RateLimiter<String, DashMapStateStore<String>, C, NoOpMiddleware<C::Instant>>,
    /// The checks left until the next sweep. The check that takes it to zero sweeps.
    until_sweep: AtomicI64,
}

impl<C: Clock + Clone> Flood<C> {
    /// Each address may make `per_minute` attempts a minute by `clock`.
    pub(super) fn new(per_minute: u32, clock: C) -> Flood<C> {
        let quota = Quota::per_minute(NonZeroU32::new(per_minute).unwrap_or(NonZeroU32::MIN));
        Flood {
            addresses: RateLimiter::dashmap_with_clock(quota, clock.clone()),
            clock,
            until_sweep: AtomicI64::new(SWEEP_AFTER),
        }
    }

    /// Count an attempt of the client address `ip`, by its [`address_key`]. Too many: the seconds it has to wait, at least one.
    pub(super) fn check(&self, ip: &str) -> Result<(), u64> {
        if self.until_sweep.fetch_sub(1, Ordering::Relaxed) == 1 {
            self.sweep();
        }
        self.addresses
            .check_key(&address_key(Some(ip)))
            .map_err(|not_until| {
                let wait = not_until.wait_time_from(self.clock.now());
                wait.as_secs().max(1)
            })
    }

    fn sweep(&self) {
        self.addresses.retain_recent();
        self.addresses.shrink_to_fit();
        let left = i64::try_from(self.addresses.len()).unwrap_or(i64::MAX);
        self.until_sweep
            .store(left.max(SWEEP_AFTER), Ordering::Relaxed);
    }
}

#[cfg(test)]
#[path = "limiter_flood_tests.rs"]
mod tests;
