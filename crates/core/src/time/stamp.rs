//! A moment taken apart in UTC and written as text: reading `2026-11-25T09:17:59.123456+00:00` (UTC only,
//! so a value is never shown at the wrong time), writing ISO 8601 / RFC 3339 with or without an offset,
//! seconds since 1970, and a distance in words ("2 days ago"). Pure code, shared by the admin, the server
//! and the exports.

use super::civil::Date;

/// A timestamp taken apart (UTC).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    pub year: u32,
    pub month: u32,
    pub day: u32,
    pub hour: u32,
    pub minute: u32,
    pub second: u32,
}

const MONTHS: [&str; 12] = [
    "Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec",
];

/// `n` as a number when `s` is exactly `len` digits.
pub(super) fn digits(s: &str, len: usize) -> Option<u32> {
    (s.len() == len && s.bytes().all(|b| b.is_ascii_digit()))
        .then(|| s.parse().ok())
        .flatten()
}

/// Read "2026-11-25T09:17:59.123456+00:00" (also with a space instead of the
/// `T`, a `Z`, or no fraction). Only UTC stamps count: a stamp with another
/// offset is not read, so no value is shown at the wrong time. None when `s`
/// is not a timestamp.
pub fn parse_iso(s: &str) -> Option<Stamp> {
    let (date, rest) = s.split_once(['T', ' '])?;
    let mut d = date.split('-');
    let (year, month, day) = (
        digits(d.next()?, 4)?,
        digits(d.next()?, 2)?,
        digits(d.next()?, 2)?,
    );
    if d.next().is_some() {
        return None;
    }
    let clock = rest
        .strip_suffix('Z')
        .or_else(|| rest.strip_suffix("+00:00"))
        .or_else(|| rest.strip_suffix("+00"))?;
    let clock = clock.split('.').next()?;
    let mut t = clock.split(':');
    let (hour, minute, second) = (
        digits(t.next()?, 2)?,
        digits(t.next()?, 2)?,
        digits(t.next()?, 2)?,
    );
    let ok = (1..=12).contains(&month)
        && (1..=31).contains(&day)
        && hour < 24
        && minute < 60
        && second < 60;
    ok.then_some(Stamp {
        year,
        month,
        day,
        hour,
        minute,
        second,
    })
}

impl Stamp {
    /// "25 Nov 2026".
    pub fn english_day(&self) -> String {
        let month = MONTHS[(self.month as usize).saturating_sub(1) % 12];
        format!("{} {month} {}", self.day, self.year)
    }

    /// "09:17".
    pub fn english_clock(&self) -> String {
        format!("{:02}:{:02}", self.hour, self.minute)
    }
}

/// "25 Nov 2026, 09:17:59".
pub fn english(t: &Stamp) -> String {
    format!(
        "{}, {:02}:{:02}:{:02}",
        t.english_day(),
        t.hour,
        t.minute,
        t.second
    )
}

/// Is `s`, read to its end, a day that exists (`2026-01-31`) or a moment of one: a clock with or without seconds and a fraction of up to
/// nine digits, then no zone, `Z` or an offset (`+06:30`, `+0630`, `+06`)? PostgreSQL reads every one of these.
pub fn is_date(s: &str) -> bool {
    match s.split_once(['T', 't', ' ']) {
        Some((day, clock)) => is_day(day) && is_clock(clock),
        None => is_day(s),
    }
}

fn is_day(s: &str) -> bool {
    let parts: Vec<&str> = s.split('-').collect();
    let [y, m, d] = parts[..] else {
        return false;
    };
    let read = digits(y, 4).zip(digits(m, 2)).zip(digits(d, 2));
    read.is_some_and(|((y, m), d)| Date::new(y as i32, m, d).is_some())
}

/// Two digits, at most `most`.
fn two(s: &str, most: u32) -> bool {
    digits(s, 2).is_some_and(|n| n <= most)
}

fn is_clock(s: &str) -> bool {
    let zone = s.find(['Z', 'z', '+', '-']).unwrap_or(s.len());
    let (clock, zone) = s.split_at(zone);
    let parts: Vec<&str> = clock.split(':').collect();
    let read = match parts[..] {
        [h, m] => two(h, 23) && two(m, 59),
        // The second 60 is a leap second.
        [h, m, s] => two(h, 23) && two(m, 59) && is_second(s),
        _ => false,
    };
    read && is_zone(zone)
}

fn is_second(s: &str) -> bool {
    let Some((whole, fraction)) = s.split_once('.') else {
        return two(s, 60);
    };
    two(whole, 60)
        && (1..=9).contains(&fraction.len())
        && fraction.bytes().all(|b| b.is_ascii_digit())
}

/// PostgreSQL takes an offset of less than 16 hours.
fn is_zone(s: &str) -> bool {
    let Some(offset) = s.strip_prefix(['+', '-']) else {
        return ["", "Z", "z"].contains(&s);
    };
    let parts = offset
        .split_once(':')
        .or_else(|| offset.split_at_checked(2).filter(|(_, m)| !m.is_empty()));
    let (hours, minutes) = parts.unwrap_or((offset, "00"));
    two(hours, 15) && two(minutes, 59)
}

/// "+06:30", "-08:00" or "+00:00" for an offset east of UTC in minutes.
pub fn offset_text(east_minutes: i32) -> String {
    let sign = if east_minutes < 0 { '-' } else { '+' };
    let m = east_minutes.unsigned_abs();
    format!("{sign}{:02}:{:02}", m / 60, m % 60)
}

/// "2026-11-25T10:17:59+01:00" from the clock and the offset east of UTC in minutes.
pub fn iso_with_offset(t: &Stamp, east_minutes: i32) -> String {
    let zone = if east_minutes == 0 {
        "Z".to_string()
    } else {
        offset_text(east_minutes)
    };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}{zone}",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    )
}

/// Seconds since 1970-01-01 00:00 UTC of a stamp, when its day exists.
pub fn epoch_of(t: &Stamp) -> Option<i64> {
    let day = Date::new(t.year as i32, t.month, t.day)?.to_days();
    Some(day * 86_400 + i64::from(t.hour * 3600 + t.minute * 60 + t.second))
}

/// Seconds since 1970-01-01 00:00 UTC of an ISO 8601 timestamp, when it is a UTC one.
pub fn epoch(iso: &str) -> Option<i64> {
    epoch_of(&parse_iso(iso)?)
}

/// The stamp (UTC) of seconds since 1970.
pub fn stamp_of(secs: i64) -> Stamp {
    let d = Date::from_days(secs.div_euclid(86_400));
    let rest = secs.rem_euclid(86_400) as u32;
    Stamp {
        year: d.y.max(0) as u32,
        month: d.m,
        day: d.d,
        hour: rest / 3600,
        minute: rest % 3600 / 60,
        second: rest % 60,
    }
}

/// An ISO 8601 timestamp (UTC) of seconds since 1970.
pub fn iso_of(secs: i64) -> String {
    let d = Date::from_days(secs.div_euclid(86_400));
    let rest = secs.rem_euclid(86_400);
    format!(
        "{}T{:02}:{:02}:{:02}+00:00",
        d.iso(),
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

/// `2026-11-26T10:00:00.123456Z` for `micros` since the Unix epoch: RFC 3339, UTC, with microseconds.
pub fn rfc3339(micros: u128) -> String {
    let secs = (micros / 1_000_000) as i64;
    let frac = (micros % 1_000_000) as u32;
    let d = Date::from_days(secs.div_euclid(86_400));
    let rest = secs.rem_euclid(86_400);
    format!(
        "{}T{:02}:{:02}:{:02}.{frac:06}Z",
        d.iso(),
        rest / 3600,
        rest % 3600 / 60,
        rest % 60
    )
}

fn plural(n: i64, unit: &str) -> String {
    if n == 1 {
        format!("1 {unit}")
    } else {
        format!("{n} {unit}s")
    }
}

/// The distance from `then` to `now` in words: "just now", "5 minutes ago", "in 3 days".
pub fn ago(now: i64, then: i64) -> String {
    let diff = now - then;
    let secs = diff.abs();
    let words = match secs {
        0..=44 => return "just now".to_string(),
        45..=3_599 => plural((secs + 30) / 60, "minute"),
        3_600..=86_399 => plural((secs + 1_800) / 3_600, "hour"),
        86_400..=2_591_999 => plural(secs / 86_400, "day"),
        2_592_000..=31_535_999 => plural(secs / 2_592_000, "month"),
        _ => plural(secs / 31_536_000, "year"),
    };
    if diff > 0 {
        format!("{words} ago")
    } else {
        format!("in {words}")
    }
}

#[cfg(test)]
#[path = "stamp_tests.rs"]
mod tests;
