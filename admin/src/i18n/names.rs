//! The names of months and weekdays, and the order of day, month and year, written from the message files. The browser writes these
//! itself (`Intl`); these are what a date shows when the browser cannot, so a page in Arabic never falls back to English
//! names. Every name is a message (`names-month-long-1`, `names-weekday-short-0`), found by a table of keys here.

use super::{key, t, text};
use headla_core::time::Stamp;

const MONTH_LONG: [&str; 12] = [
    key!("names-month-long-1"),
    key!("names-month-long-2"),
    key!("names-month-long-3"),
    key!("names-month-long-4"),
    key!("names-month-long-5"),
    key!("names-month-long-6"),
    key!("names-month-long-7"),
    key!("names-month-long-8"),
    key!("names-month-long-9"),
    key!("names-month-long-10"),
    key!("names-month-long-11"),
    key!("names-month-long-12"),
];

const MONTH_SHORT: [&str; 12] = [
    key!("names-month-short-1"),
    key!("names-month-short-2"),
    key!("names-month-short-3"),
    key!("names-month-short-4"),
    key!("names-month-short-5"),
    key!("names-month-short-6"),
    key!("names-month-short-7"),
    key!("names-month-short-8"),
    key!("names-month-short-9"),
    key!("names-month-short-10"),
    key!("names-month-short-11"),
    key!("names-month-short-12"),
];

const WEEKDAY_LONG: [&str; 7] = [
    key!("names-weekday-long-0"),
    key!("names-weekday-long-1"),
    key!("names-weekday-long-2"),
    key!("names-weekday-long-3"),
    key!("names-weekday-long-4"),
    key!("names-weekday-long-5"),
    key!("names-weekday-long-6"),
];

const WEEKDAY_SHORT: [&str; 7] = [
    key!("names-weekday-short-0"),
    key!("names-weekday-short-1"),
    key!("names-weekday-short-2"),
    key!("names-weekday-short-3"),
    key!("names-weekday-short-4"),
    key!("names-weekday-short-5"),
    key!("names-weekday-short-6"),
];

/// The name of month `m` (1 to 12) in the language of the admin: "November" (`long`) or "Nov".
pub fn month(m: u32, long: bool) -> String {
    let table = if long { &MONTH_LONG } else { &MONTH_SHORT };
    text(table[(m as usize).saturating_sub(1) % 12], &[])
}

/// The name of weekday `wd` (0 for Sunday) in the language of the admin: "Thursday" (`long`) or "Th".
pub fn weekday(wd: u32, long: bool) -> String {
    let table = if long { &WEEKDAY_LONG } else { &WEEKDAY_SHORT };
    text(table[wd as usize % 7], &[])
}

/// Whether the language writes the month of a date whole ("December") and not short ("Dec"): in some languages the short names are signs that read as odd (issue #1519).
pub fn month_whole() -> bool {
    t!("names-day-month-whole") == "yes"
}

/// The day of a stamp as the language writes it: "25 Nov 2026".
pub fn day(stamp: &Stamp) -> String {
    t!(
        "names-day-month-year",
        day = stamp.day,
        month = month(stamp.month, month_whole()),
        year = stamp.year
    )
}

/// What a box for a date shows while it is empty, in the order and with the separator of the locale: `dd/mm/yyyy`, `mm.dd.yyyy`.
/// `order` lists the parts first to last (`'d'`, `'m'`, `'y'`).
pub fn date_hint(order: [char; 3], sep: char) -> String {
    let part = |c: char| match c {
        'd' => t!("names-hint-day"),
        'm' => t!("names-hint-month"),
        _ => t!("names-hint-year"),
    };
    let parts: Vec<String> = order.iter().map(|c| part(*c)).collect();
    parts.join(&sep.to_string())
}
