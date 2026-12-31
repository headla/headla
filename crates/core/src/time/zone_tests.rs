//! Tests of a zone: its label, and its offset at an instant across a change of summer time (issue #109). The clock of Europe/Berlin
//! is written here from the rule of the European Union (summer time from 01:00 UTC on the last Sunday of March to 01:00 UTC on the
//! last Sunday of October, +01:00 outside it and +02:00 inside), as a browser would read it.

use super::*;
use crate::time::stamp::{epoch_of, parse_iso, stamp_of};

#[test]
fn a_zone_is_labelled_with_its_name_and_offset() {
    assert_eq!(Zone::utc().label(), "UTC (UTC+00:00)");
    let yangon = Zone {
        name: "Asia/Yangon".into(),
        east_minutes: 390,
    };
    assert_eq!(yangon.label(), "Asia/Yangon (UTC+06:30)");
    // The short name written after a clock in every list and panel (review of issue #109): UTC is just "UTC", another zone its offset.
    assert_eq!(Zone::utc().short(), "UTC");
    assert_eq!(yangon.short(), "UTC+06:30");
    let behind = Zone {
        name: "America/New_York".into(),
        east_minutes: -300,
    };
    assert_eq!(behind.short(), "UTC-05:00");
    // Another zone at UTC's offset is still written by its offset, never by its own name (a name is not a short zone).
    let london_in_winter = Zone {
        name: "Europe/London".into(),
        east_minutes: 0,
    };
    assert_eq!(london_in_winter.short(), "UTC+00:00");
}

/// The clock of Europe/Berlin at a UTC instant of 2026 (the changes are on 29 March and 25 October at 01:00 UTC).
fn berlin_wall(instant: &Stamp) -> Stamp {
    let secs = epoch_of(instant).unwrap_or(0);
    let spring = epoch_of(&parse_iso("2026-03-29T01:00:00Z").unwrap()).unwrap();
    let autumn = epoch_of(&parse_iso("2026-10-25T01:00:00Z").unwrap()).unwrap();
    let hours = if (spring..autumn).contains(&secs) {
        2
    } else {
        1
    };
    stamp_of(secs + hours * 3600)
}

/// The tooltip of the UTC instant `iso` in Europe/Berlin.
fn berlin(iso: &str) -> String {
    let instant = parse_iso(iso).unwrap();
    let wall = berlin_wall(&instant);
    Zone::at("Europe/Berlin", &instant, &wall)
        .unwrap()
        .stamp_text(&wall)
}

#[test]
fn each_time_has_the_offset_of_its_own_instant_across_the_spring_change() {
    assert_eq!(
        berlin("2026-03-29T00:59:59Z"),
        "2026-03-29T01:59:59+01:00 Europe/Berlin"
    );
    // 02:00 to 02:59 does not happen in Berlin that night: the clock goes from 01:59:59 to 03:00:00.
    assert_eq!(
        berlin("2026-03-29T01:00:00Z"),
        "2026-03-29T03:00:00+02:00 Europe/Berlin"
    );
    assert_eq!(
        berlin("2026-01-15T12:00:00Z"),
        "2026-01-15T13:00:00+01:00 Europe/Berlin"
    );
    assert_eq!(
        berlin("2026-07-15T12:00:00Z"),
        "2026-07-15T14:00:00+02:00 Europe/Berlin"
    );
}

#[test]
fn the_hour_that_happens_twice_in_autumn_is_told_apart_by_its_offset() {
    let first = berlin("2026-10-25T00:30:00Z");
    let second = berlin("2026-10-25T01:30:00Z");
    assert_eq!(first, "2026-10-25T02:30:00+02:00 Europe/Berlin");
    assert_eq!(second, "2026-10-25T02:30:00+01:00 Europe/Berlin");
}

// The closest test is `each_time_has_the_offset_of_its_own_instant_across_the_spring_change`: it writes a clock the browser gave, while
// this one computes the clock from the offset, as the server does. `crates/services/tests/zones.rs` does it with the real zone rules.
#[test]
fn an_instant_is_written_for_an_email_with_the_clock_the_offset_and_the_name_of_the_zone() {
    let at = |iso: &str, name: &str, east_minutes: i32| {
        let secs = epoch_of(&parse_iso(iso).unwrap()).unwrap();
        let name = name.to_string();
        Zone { name, east_minutes }.moment(secs)
    };
    assert_eq!(
        at("2026-03-29T00:59:59Z", "Europe/Berlin", 60),
        "2026-03-29 01:59 UTC+01:00 (Europe/Berlin)"
    );
    assert_eq!(
        at("2026-03-29T01:00:00Z", "Europe/Berlin", 120),
        "2026-03-29 03:00 UTC+02:00 (Europe/Berlin)"
    );
    // The hour that happens twice in autumn is told apart by the offset.
    assert_eq!(
        at("2026-10-25T00:30:00Z", "Europe/Berlin", 120),
        "2026-10-25 02:30 UTC+02:00 (Europe/Berlin)"
    );
    assert_eq!(
        at("2026-10-25T01:30:00Z", "Europe/Berlin", 60),
        "2026-10-25 02:30 UTC+01:00 (Europe/Berlin)"
    );
    // The day is the day of the zone: after midnight in Yangon, still the year before in New York.
    assert_eq!(
        at("2026-12-31T22:13:20Z", "Asia/Yangon", 390),
        "2027-01-01 04:43 UTC+06:30 (Asia/Yangon)"
    );
    assert_eq!(
        at("2027-01-01T02:05:00Z", "America/New_York", -300),
        "2026-12-31 21:05 UTC-05:00 (America/New_York)"
    );
    // Another zone at UTC's offset still says its name; UTC is only "UTC".
    assert_eq!(
        at("2026-01-05T09:07:00Z", "Europe/London", 0),
        "2026-01-05 09:07 UTC+00:00 (Europe/London)"
    );
    assert_eq!(at("2026-01-05T09:07:00Z", "UTC", 0), "2026-01-05 09:07 UTC");
    assert_eq!(Zone::utc().moment(0), "1970-01-01 00:00 UTC");
    assert_eq!(Zone::utc().moment(86_399), "1970-01-01 23:59 UTC");
}

#[test]
fn utc_is_written_with_z_and_a_half_hour_zone_with_its_minutes() {
    let instant = parse_iso("2026-12-20T10:00:00Z").unwrap();
    let utc = Zone::at("UTC", &instant, &instant).unwrap();
    assert_eq!(utc, Zone::utc());
    assert_eq!(utc.stamp_text(&instant), "2026-12-20T10:00:00Z UTC");
    let wall = parse_iso("2026-12-20T16:30:00Z").unwrap();
    let yangon = Zone::at("Asia/Yangon", &instant, &wall).unwrap();
    assert_eq!(yangon.east_minutes, 390);
    assert_eq!(
        yangon.stamp_text(&wall),
        "2026-12-20T16:30:00+06:30 Asia/Yangon"
    );
    let not_a_day = Stamp {
        month: 13,
        ..instant
    };
    assert_eq!(Zone::at("UTC", &instant, &not_a_day), None);
}
