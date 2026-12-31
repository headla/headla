//! The time zone the admin writes times in (issue #109): the zone the person chose, else the project's default, else the browser's.
//! It is kept here once, like the language, so every time cell, tooltip and the right panel read the same zone and are drawn again
//! when it changes.

use headla_core::time::{iso_of, stamp_of, Date, Stamp, Time};
use std::cell::RefCell;

thread_local! {
    /// The zone chosen by the person or the project (None: the browser's).
    static CHOSEN: RefCell<Option<String>> = const { RefCell::new(None) };
}

/// The zone to use: the person's own, else the project's default (None: the browser's).
pub fn pick(own: Option<&str>, project: Option<&str>) -> Option<String> {
    own.or(project)
        .map(str::trim)
        .filter(|z| !z.is_empty())
        .map(String::from)
}

/// Write the times in `chosen` (None: the browser's zone); the screen is drawn again when it changes.
pub fn set_zone(chosen: Option<String>) {
    let changed =
        CHOSEN.with(|c| std::mem::replace(&mut *c.borrow_mut(), chosen.clone()) != chosen);
    if changed {
        super::redraw();
    }
}

/// The name of the zone times are written in: the chosen one when the browser knows it, else the browser's own.
pub fn zone_name() -> String {
    CHOSEN
        .with(|c| c.borrow().clone())
        .filter(|z| crate::platform::time::knows(z))
        .unwrap_or_else(crate::platform::time::zone_name)
}

/// The day and the time of day now where the times are written (in UTC when `utc`): what Today and Now put in and the day a
/// filter's quick ranges count from, so a day picked in a form or a filter is the day the lists show (review 2 of issue #109).
pub fn clock_now(utc: bool) -> (Date, Time) {
    if utc {
        return crate::platform::time::clock_now(None);
    }
    crate::platform::time::clock_now(Some(&zone_name()))
}

/// The short name of the zone times are written in, as a label names it: "UTC", else its offset now ("UTC+06:30").
pub fn short_name() -> String {
    crate::platform::time::zone_now(&zone_name()).short()
}

/// What the clock reads at the instant `secs` (seconds since 1970) where the times are written, with the offset of that instant.
pub fn clock_at(secs: i64) -> Stamp {
    crate::platform::time::local_clock(&iso_of(secs), &zone_name())
        .map_or_else(|| stamp_of(secs), |(wall, _)| wall)
}

/// Today where the times are written.
pub fn today() -> Date {
    clock_now(false).0
}

/// The zones a person can choose, as (name, label): the label is the zone's city with the offset it has now ("New York
/// (UTC-05:00)"), so a person sees what a name means. Worked out once per page load (the offsets of ~420
/// zones), as the list is long.
pub fn options() -> Vec<(String, String)> {
    thread_local! {
        static ALL: Vec<(String, String)> = headla_core::time::zones::offered()
            .into_iter()
            .map(|z| (z.to_string(), label(z)))
            .collect();
    }
    ALL.with(Clone::clone)
}

/// A zone as an editor reads it: its city and the offset it has now ("Yangon (UTC+06:30)", "New York (UTC-05:00)"); UTC is just
/// "UTC". No IANA id with its slash is shown, and the label stays short enough to show whole in a select on a phone (review 2 of
/// issue #109).
pub fn label(name: &str) -> String {
    if name == "UTC" {
        return name.to_string();
    }
    let offset = crate::platform::time::zone_now(name).short();
    let city = name.rsplit('/').next().unwrap_or(name).replace('_', " ");
    format!("{city} ({offset})")
}

#[cfg(test)]
mod tests {
    // New: no admin test picks a zone; the closest, `a_message_is_written_in_the_language_of_the_admin` in `mod_tests.rs`,
    // sets the language, a value of its own.
    use super::*;

    #[test]
    fn the_own_zone_wins_then_the_project_then_the_browser() {
        assert_eq!(
            pick(Some("Asia/Yangon"), Some("Europe/Berlin")).as_deref(),
            Some("Asia/Yangon")
        );
        assert_eq!(
            pick(None, Some("Europe/Berlin")).as_deref(),
            Some("Europe/Berlin")
        );
        assert_eq!(pick(None, None), None);
        assert_eq!(pick(Some(" "), None), None);
        set_zone(pick(None, Some("Europe/Berlin")));
        assert_eq!(zone_name(), "Europe/Berlin");
        set_zone(None);
        assert_eq!(
            zone_name(),
            "UTC",
            "the browser's zone (UTC outside a browser)"
        );
    }

    #[test]
    fn a_zone_is_offered_by_its_name_read_with_spaces() {
        let all = options();
        let york = all.iter().find(|(v, _)| v == "America/New_York");
        // Outside a browser every zone reads as UTC; in the browser the step `time-zones` reads "Yangon (UTC+06:30)". The id with
        // its slash is never shown.
        assert_eq!(york.map(|(_, l)| l.as_str()), Some("New York (UTC)"));
        assert!(
            all.iter().all(|(_, l)| !l.contains('/')),
            "no label is an id"
        );
        assert_eq!(label("UTC"), "UTC");
        assert!(!all.iter().any(|(v, _)| v == "Asia/Rangoon"));
    }
}
