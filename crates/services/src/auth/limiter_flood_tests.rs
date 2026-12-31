//! The flood guard keeps no address longer than it needs it (issue #2070).

use super::*;
use governor::clock::FakeRelativeClock;
use std::time::Duration;

fn at_most(per_minute: u32) -> (Flood<FakeRelativeClock>, FakeRelativeClock) {
    let clock = FakeRelativeClock::default();
    (Flood::new(per_minute, clock.clone()), clock)
}

#[test]
fn a_flood_from_ever_new_addresses_does_not_fill_the_memory() {
    let (flood, clock) = at_most(60);
    let mut most = 0;
    // 100 new addresses a second for 1000 seconds.
    for n in 0..100_000_u32 {
        if n % 100 == 0 {
            clock.advance(Duration::from_secs(1));
        }
        let ip = std::net::Ipv4Addr::from(0x0a00_0000 + n);
        assert_eq!(flood.check(&ip.to_string()), Ok(()));
        most = most.max(flood.addresses.len());
    }
    // What a sweep leaves (the addresses of the last seconds) and the checks until the next one.
    assert!(most <= 1024 + 300, "{most}");
}

#[test]
fn a_sweep_waits_for_as_many_checks_as_addresses_are_left() {
    let (flood, clock) = at_most(60);
    // All in one moment: nothing can go, so a sweep comes after 1024 checks, then after 1024, 2047 and 4094 more.
    for (checks, next) in [(1024, 1024), (1024, 2047), (2047, 4094)] {
        for n in 0..checks {
            flood.check(&format!("{next} {n}")).unwrap();
        }
        assert_eq!(flood.until_sweep.load(Ordering::Relaxed), next, "{checks}");
    }
    assert_eq!(flood.addresses.len(), 4095);
    clock.advance(Duration::from_secs(60));
    for _ in 0..4094 {
        flood.check("one").ok();
    }
    assert_eq!(flood.addresses.len(), 1);
    // Between two sweeps a check only counts down: a sweep at each check would walk through all entries every time.
    flood.check("one").ok();
    assert_eq!(flood.until_sweep.load(Ordering::Relaxed), 1023);
}

#[test]
fn an_address_that_floods_stays_refused_after_a_sweep() {
    let (flood, clock) = at_most(3);
    for _ in 0..3 {
        assert_eq!(flood.check("10.1.1.1"), Ok(()));
    }
    assert_eq!(flood.check("10.1.1.1"), Err(20));
    clock.advance(Duration::from_secs(5));
    flood.sweep();
    assert_eq!(flood.check("10.1.1.1"), Err(15));
    clock.advance(Duration::from_secs(15));
    flood.sweep();
    assert_eq!(flood.check("10.1.1.1"), Ok(()), "one try came back");
    assert_eq!(flood.check("10.1.1.1"), Err(20));
}
