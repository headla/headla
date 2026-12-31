//! The counters of the general rate limit in memory, used while Redis is not there (`api_limiter.rs`).
//!
//! They never hold more than a fixed number of names; `bounded.rs` decides which one makes room (issue #1864).

use super::super::bounded::{Bounded, Kept};
use std::time::Instant;

/// The requests of one name in one window.
struct Counter {
    window: u64,
    count: u32,
}

impl Kept for Counter {}

/// The counters of at most `cap` names.
pub(super) struct Memory(Bounded<Counter>);

impl Memory {
    pub(super) fn new(cap: usize) -> Memory {
        Memory(Bounded::new(cap))
    }

    /// Add one to the counter of `name` in `window` and return it. A counter of another window starts again.
    pub(super) fn count_up(&self, name: &str, window: u64) -> u32 {
        let new = || Counter { window, count: 0 };
        self.0.with(name, Instant::now(), new, |c| {
            if c.window != window {
                *c = new();
            }
            c.count = c.count.saturating_add(1);
            c.count
        })
    }

    /// How many names it holds.
    #[cfg(test)]
    pub(super) fn held(&self) -> usize {
        self.0.names().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Issue #1864. Closest test: `a_flood_of_made_up_tokens_does_not_reset_the_counter_of_an_address` in `api_limiter.rs`, which
    /// sees only whether a request is refused; which counter goes, and that one goes at a time, needs the counts.
    #[test]
    fn a_new_name_without_room_takes_the_place_of_the_one_unused_for_the_longest_time() {
        let m = Memory::new(3);
        for (name, count) in [("a", 1), ("b", 1), ("c", 1), ("a", 2)] {
            assert_eq!(m.count_up(name, 7), count, "{name}");
        }
        // `b` is the oldest now, although `a` came first.
        assert_eq!(m.count_up("d", 7), 1);
        for (name, count) in [("c", 2), ("a", 3), ("d", 2)] {
            assert_eq!(m.count_up(name, 7), count, "{name}");
        }
        assert_eq!(m.count_up("b", 7), 1, "b was forgotten");
        assert_eq!(m.count_up("a", 7), 4, "and c went for it");
        assert_eq!(m.count_up("a", 8), 1, "another window");
        assert_eq!(m.held(), 3);
    }

    /// Issue #1947. Closest test: `a_new_name_without_room_takes_the_place_of_the_one_unused_for_the_longest_time`, in which no
    /// change fails; a panic poisons the lock, and the counters of everybody else must still be there after it.
    #[test]
    fn a_panic_while_one_counter_changes_leaves_the_other_counters() {
        let m = Memory::new(3);
        assert_eq!(m.count_up("a", 7), 1);
        let failed = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let new = || Counter {
                window: 7,
                count: 0,
            };
            m.0.with("b", Instant::now(), new, |_| panic!("a change that fails"))
        }));
        assert!(failed.is_err());
        assert_eq!(m.count_up("a", 7), 2);
    }
}
