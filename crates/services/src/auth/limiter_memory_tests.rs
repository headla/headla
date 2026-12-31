//! Tests of the limiter's counters in memory (`limiter_memory.rs`): how many there are, and which one makes room (`bounded.rs`). The epochs
//! are shown on both stores in `crates/services/tests/limiter_give_back.rs`.

use super::super::{Limiter, SIGN_IN};
use super::*;
use headla_cache::Cache;
use headla_core::{FAILURE_MEMORY_SECS, PER_IP};
use std::sync::Arc;

const HOUR: Duration = Duration::from_secs(FAILURE_MEMORY_SECS);
const MINUTE: Duration = Duration::from_secs(60);

/// One failure of `name` at `now`, and how many it has.
fn fail(m: &Memory, name: &str, now: Instant) -> u32 {
    m.with_counter(name, now, HOUR, |e| {
        e.failures += 1;
        e.failures
    })
}

/// Lock `name` at `now` for `time`.
fn lock(m: &Memory, name: &str, now: Instant, time: Duration) {
    m.with_counter(name, now, HOUR, |e| {
        e.lock_for(time.as_secs(), now);
        // No seconds: no lock, and the one it has stays.
        e.lock_for(0, now);
    });
}

/// Issue #1947. Closest test: `an_address_is_locked_after_its_own_free_failures` in `limiter_tests.rs`, which counts a few names;
/// this one needs more names than the memory holds, and looks at how many are kept.
#[tokio::test]
async fn a_flood_of_new_emails_keeps_the_memory_at_its_size_and_a_locked_address_locked() {
    let cache = Arc::new(Cache::new("redis://127.0.0.1:1", "headla:test:flood:"));
    let l = Limiter::new(cache);
    for _ in 0..=PER_IP.free {
        l.failed_address(SIGN_IN, "10.9.9.9", PER_IP).await;
    }
    for i in 0..=MEMORY_KEYS {
        l.failed("10.0.0.1", &format!("made-up-{i}@example.com"))
            .await;
    }
    assert_eq!(l.memory.0.names().len(), 10_000);
    assert!(l.check_address(SIGN_IN, "10.9.9.9").await.is_err());
}

/// Issue #1947. It takes the place of the test of the clean-up that this rule replaced (#749). Closest test: the flood above,
/// which sees only how many counters are left; which one goes needs a small memory and the counts.
#[test]
fn a_new_counter_takes_the_place_of_the_one_unused_for_the_longest_time() {
    let (m, now) = (Memory::new(3), Instant::now());
    for (name, count) in [("a", 1), ("b", 1), ("c", 1), ("a", 2)] {
        assert_eq!(fail(&m, name, now), count, "{name}");
    }
    // `b` is the oldest now, although `a` came first; keeping an attempt is a use too.
    fail(&m, "d", now);
    assert_eq!(m.0.names(), ["a", "c", "d"]);
    m.renew("c", now);
    m.renew("gone", now);
    fail(&m, "e", now);
    assert_eq!(m.0.names(), ["c", "d", "e"]);
    assert_eq!(fail(&m, "c", now), 2, "it kept its count");
    m.forget("c");
    assert_eq!(m.0.names(), ["d", "e"]);
    // A failure as old as the memory is forgotten, a younger one is not.
    let tick = Duration::from_millis(1);
    assert_eq!(fail(&m, "d", now + HOUR - tick), 2);
    assert_eq!(fail(&m, "d", now + HOUR), 1);
}

/// Issue #1947. Closest test: `a_new_counter_takes_the_place_of_the_one_unused_for_the_longest_time`, where nothing is locked.
#[test]
fn a_locked_counter_goes_after_the_open_ones_until_its_lock_ends() {
    let (m, now) = (Memory::new(3), Instant::now());
    lock(&m, "locked", now, MINUTE);
    for name in ["a", "b", "c"] {
        fail(&m, name, now);
    }
    assert_eq!(m.0.names(), ["b", "c", "locked"]);
    assert_eq!(m.lock_left("locked", now), 61);
    let ends = now + MINUTE;
    assert_eq!(m.lock_left("locked", ends), 0);
    // Its lock has ended: it is the one unused for the longest time.
    fail(&m, "d", ends);
    assert_eq!(m.0.names(), ["b", "c", "d"]);
    // A lock that an attempt gives back ends at once, but only by an attempt of the same epoch.
    let epoch = m.with_counter("b", ends, HOUR, |e| {
        e.lock_for(60, ends);
        e.epoch
    });
    m.give_back("b", 0, true);
    assert!(m.lock_left("b", ends) > 0);
    m.give_back("b", epoch, true);
    m.give_back("gone", epoch, true);
    assert_eq!(m.lock_left("b", ends), 0);
    for name in ["e", "f", "g"] {
        fail(&m, name, ends);
    }
    assert_eq!(m.0.names(), ["e", "f", "g"]);
}

/// Issue #1947. Closest test: `a_locked_counter_goes_after_the_open_ones_until_its_lock_ends`, with one locked counter; here they
/// hold every place, and failures of a new name must still add up while others are counted beside it.
#[test]
fn locked_counters_leave_a_tenth_of_the_places_to_the_others() {
    let (m, now) = (Memory::new(20), Instant::now());
    for i in 0..20 {
        // The one locked last ends first.
        lock(&m, &format!("locked {i:02}"), now, MINUTE * (30 - i));
    }
    for (name, count) in [("a", 1), ("b", 1), ("a", 2), ("b", 2), ("c", 1), ("a", 3)] {
        assert_eq!(fail(&m, name, now), count, "{name}");
    }
    let held = m.0.names();
    assert_eq!(held[..3], ["a", "b", "c"]);
    assert_eq!((held.len(), held[19].as_str()), (20, "locked 16"));
    // The open ones have their tenth: from here on they make room for each other.
    fail(&m, "d", now);
    let held = m.0.names();
    assert_eq!(held[..3], ["a", "c", "d"]);
    assert_eq!((held.len(), held[19].as_str()), (20, "locked 16"));
}
