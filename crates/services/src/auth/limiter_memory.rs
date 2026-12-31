//! The limiter's counters in memory, used while Redis is not there (`limiter.rs`).
//!
//! Each counter has an epoch that changes whenever it starts again: when it is new, or its failures were forgotten after
//! their memory ran out. A counter that is forgotten (a right answer cleared it) starts again with a new epoch too. An
//! attempt remembers the epoch it was counted in, and giving it back changes nothing once the counter has started again,
//! so a late give-back never takes away an attempt that belongs to someone else (issue #831).
//!
//! There are never more than [`MEMORY_KEYS`] of them; `bounded.rs` decides which one makes room (issue #1947).

use super::super::bounded::{Bounded, Kept};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// The most counters kept in memory.
pub(super) const MEMORY_KEYS: usize = 10_000;

/// The next epoch of a counter; 0 is never given out.
static NEXT_EPOCH: AtomicU64 = AtomicU64::new(1);

fn next_epoch() -> u64 {
    NEXT_EPOCH.fetch_add(1, Ordering::Relaxed)
}

/// Failures of one key, kept in memory when Redis is not there.
pub(super) struct Entry {
    pub(super) failures: u32,
    pub(super) last: Instant,
    locked_until: Option<Instant>,
    /// Changes each time the counter starts again.
    pub(super) epoch: u64,
}

impl Kept for Entry {
    fn locked_until(&self) -> Option<Instant> {
        self.locked_until
    }
}

impl Entry {
    /// Seconds left at `now` on its lock (0 = free).
    pub(super) fn lock_left(&self, now: Instant) -> u64 {
        self.locked_until
            .filter(|until| *until > now)
            .map_or(0, |until| (until - now).as_secs() + 1)
    }

    /// Lock it for `secs` seconds from `now` on; 0 leaves it as it is.
    pub(super) fn lock_for(&mut self, secs: u64, now: Instant) {
        if secs > 0 {
            self.locked_until = Some(now + Duration::from_secs(secs));
        }
    }
}

/// The in-memory counters of a limiter.
pub(super) struct Memory(Bounded<Entry>);

impl Memory {
    pub(super) fn new(cap: usize) -> Memory {
        Memory(Bounded::new(cap))
    }

    /// Use the counter `name` at `now` in one step: `change` gets it and its answer comes back. A new name gets a new counter,
    /// and failures older than `memory` are forgotten first (the counter starts again, in a new epoch).
    pub(super) fn with_counter<R>(
        &self,
        name: &str,
        now: Instant,
        memory: Duration,
        change: impl FnOnce(&mut Entry) -> R,
    ) -> R {
        let new = || Entry {
            failures: 0,
            last: now,
            locked_until: None,
            epoch: next_epoch(),
        };
        self.0.with(name, now, new, |e| {
            if now.duration_since(e.last) >= memory {
                e.failures = 0;
                e.epoch = next_epoch();
            }
            change(e)
        })
    }

    /// Seconds left at `now` on the lock of `name` (0 = free).
    pub(super) fn lock_left(&self, name: &str, now: Instant) -> u64 {
        self.0.look(name, |e| e.lock_left(now)).unwrap_or(0)
    }

    /// Remember the failures of `name` from `now` on. Nothing happens when the counter is gone.
    pub(super) fn renew(&self, name: &str, now: Instant) {
        self.0.with_held(name, |e| e.last = now);
    }

    /// Take back one attempt of the epoch `epoch` from the counter `name`, and lift its lock when `locked`. Nothing changes
    /// when the counter is gone or has started again since.
    pub(super) fn give_back(&self, name: &str, epoch: u64, locked: bool) {
        self.0.with_held(name, |e| {
            if e.epoch != epoch {
                return;
            }
            e.failures = e.failures.saturating_sub(1);
            if locked {
                e.locked_until = None;
            }
        });
    }

    /// Forget the counter and the lock of `name`.
    pub(super) fn forget(&self, name: &str) {
        self.0.forget(name);
    }
}

#[cfg(test)]
#[path = "limiter_memory_tests.rs"]
mod tests;
