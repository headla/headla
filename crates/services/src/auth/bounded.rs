//! A fixed number of counters in memory, by name: the store both rate limits use while Redis is not there
//! (`limiter_memory.rs`, `api_limiter_memory.rs`).
//!
//! When a new counter finds no room, the one nobody has used for the longest time goes, and only that one. So a flood of new
//! names neither fills the memory nor starts the count of a caller who goes on asking again, and no use walks through all
//! the counters (issues #1864 and #1947).
//!
//! A locked counter goes last, the one whose lock ends first before the others. A tenth of the places is kept from the
//! locked ones: if they could take every place, new counters would only push each other out, and nobody's failures would
//! add up any more.

use std::collections::{BTreeMap, HashMap};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Instant;

/// Locked counters leave one place in this many to the others.
const OPEN_SHARE: usize = 10;

/// What a [`Bounded`] holds.
pub(super) trait Kept {
    /// The end of its lock. A counter that is never locked keeps the default.
    fn locked_until(&self) -> Option<Instant> {
        None
    }
}

/// Where a counter stands: the end of its lock, if it has one, and the number of its last use.
type Place = (Option<Instant>, u64);

/// The counters by name, and each name once more in the order in which they make room.
struct Counters<T> {
    by_name: HashMap<Arc<str>, (T, Place)>,
    /// The counters without a lock by their last use, the oldest first.
    open: BTreeMap<u64, Arc<str>>,
    /// The counters with a lock by its end, the earliest first. One whose lock has ended moves to `open` when room is needed.
    locked: BTreeMap<(Instant, u64), Arc<str>>,
    /// The number of the last use.
    uses: u64,
}

impl<T: Kept> Counters<T> {
    /// Take the counter `name` out, to change it and [`Counters::put`] it back.
    fn take_out(&mut self, name: &str) -> Option<(Arc<str>, T)> {
        let (name, (kept, place)) = self.by_name.remove_entry(name)?;
        match place {
            (Some(until), used) => self.locked.remove(&(until, used)),
            (None, used) => self.open.remove(&used),
        };
        Some((name, kept))
    }

    /// Put a counter in as the one used last.
    fn put(&mut self, name: Arc<str>, kept: T) {
        self.uses += 1;
        let (until, used) = (kept.locked_until(), self.uses);
        match until {
            Some(until) => self.locked.insert((until, used), name.clone()),
            None => self.open.insert(used, name.clone()),
        };
        self.by_name.insert(name, (kept, (until, used)));
    }

    /// Make room for one more counter when there are `cap`.
    fn make_room(&mut self, cap: usize, now: Instant) {
        if self.by_name.len() < cap {
            return;
        }
        self.unlock_ended(now);
        let gone = if self.open.len() > cap / OPEN_SHARE {
            self.open.pop_first().map(|(_, name)| name)
        } else {
            self.locked.pop_first().map(|(_, name)| name)
        };
        if let Some(name) = gone {
            self.by_name.remove(&name);
        }
    }

    /// Counters whose lock has ended wait among the others again, by their last use. Each lock is moved at most once.
    fn unlock_ended(&mut self, now: Instant) {
        while let Some(first) = self.locked.first_entry() {
            let (until, used) = *first.key();
            if until > now {
                return;
            }
            let name = first.remove();
            if let Some((_, place)) = self.by_name.get_mut(&name) {
                *place = (None, used);
                self.open.insert(used, name);
            }
        }
    }
}

/// At most `cap` counters by name.
pub(super) struct Bounded<T> {
    cap: usize,
    counters: Mutex<Counters<T>>,
}

impl<T: Kept> Bounded<T> {
    pub(super) fn new(cap: usize) -> Bounded<T> {
        let counters = Mutex::new(Counters {
            by_name: HashMap::new(),
            open: BTreeMap::new(),
            locked: BTreeMap::new(),
            uses: 0,
        });
        Bounded { cap, counters }
    }

    fn held(&self) -> MutexGuard<'_, Counters<T>> {
        self.counters.lock().unwrap_or_else(|p| p.into_inner())
    }

    /// Use the counter `name` at `now` in one step: `change` gets it, and its answer comes back. A new name gets `new`.
    pub(super) fn with<R>(
        &self,
        name: &str,
        now: Instant,
        new: impl FnOnce() -> T,
        change: impl FnOnce(&mut T) -> R,
    ) -> R {
        let mut held = self.held();
        let (name, mut kept) = held.take_out(name).unwrap_or_else(|| (name.into(), new()));
        let answer = change(&mut kept);
        held.make_room(self.cap, now);
        held.put(name, kept);
        answer
    }

    /// The same for a counter that must be there; nothing happens when it is gone.
    pub(super) fn with_held(&self, name: &str, change: impl FnOnce(&mut T)) {
        let mut held = self.held();
        if let Some((name, mut kept)) = held.take_out(name) {
            change(&mut kept);
            held.put(name, kept);
        }
    }

    /// Look at the counter `name`; looking is no use of it.
    pub(super) fn look<R>(&self, name: &str, read: impl FnOnce(&T) -> R) -> Option<R> {
        self.held().by_name.get(name).map(|(kept, _)| read(kept))
    }

    pub(super) fn forget(&self, name: &str) {
        self.held().take_out(name);
    }

    /// The names it holds, sorted. Every name must stand in exactly one of the two orders.
    #[cfg(test)]
    pub(super) fn names(&self) -> Vec<String> {
        let held = self.held();
        let sorted = |names: Vec<&Arc<str>>| {
            let mut names: Vec<_> = names.iter().map(|n| n.to_string()).collect();
            names.sort();
            names
        };
        let by_name = sorted(held.by_name.keys().collect());
        let ordered = sorted(held.open.values().chain(held.locked.values()).collect());
        assert_eq!(by_name, ordered);
        by_name
    }
}
