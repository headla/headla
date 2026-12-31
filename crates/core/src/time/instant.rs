//! An exact moment as a client sends it: RFC 3339 with an offset ("2027-12-31T23:59:59.5+06:30"), read as microseconds since 1970 and
//! written again in UTC. `stamp::parse_iso` reads UTC only, for values that are shown; this reads any offset, for values that are kept.

use super::civil::Date;
use super::stamp::{digits, epoch_of, is_date, iso_of, parse_iso};

/// The microseconds of one second.
const SECOND: i64 = 1_000_000;

/// Read an RFC 3339 time: a day, `T`, the clock with its seconds, a fraction when there is one (what is finer than a microsecond is left
/// out) and the offset (`Z` or `+06:30`). The answer is the microseconds since 1970-01-01 00:00 UTC. None for any other text: a plain
/// day or a time without an offset is no moment. A moment outside the years 1 to 9999 (in UTC) is none either.
pub fn parse_rfc3339(text: &str) -> Option<i64> {
    let text = text.to_ascii_uppercase();
    let (wall, east_minutes) = split_offset(&text)?;
    let (clock, fraction) = match wall.split_once('.') {
        Some((clock, part)) => (clock, micros_of(part)?),
        None => (wall, 0),
    };
    // Exactly "2027-12-31T23:59:59": the reader of stamps also takes a space for the T and passes over what follows the seconds.
    if clock.len() != 19 || clock.as_bytes()[10] != b'T' {
        return None;
    }
    let secs = epoch_of(&parse_iso(&format!("{clock}Z"))?)? - east_minutes * 60;
    let year = Date::from_days(secs.div_euclid(86_400)).y;
    (1..=9999)
        .contains(&year)
        .then_some(secs * SECOND + fraction)
}

/// The text before the offset, and the offset east of UTC in minutes.
fn split_offset(text: &str) -> Option<(&str, i64)> {
    if let Some(wall) = text.strip_suffix('Z') {
        return Some((wall, 0));
    }
    let (wall, offset) = text.split_at_checked(text.len().checked_sub(6)?)?;
    let sign = match offset.as_bytes()[0] {
        b'+' => 1,
        b'-' => -1,
        _ => return None,
    };
    let (hours, minutes) = offset[1..].split_once(':')?;
    let (hours, minutes) = (digits(hours, 2)?, digits(minutes, 2)?);
    (hours < 24 && minutes < 60).then_some((wall, sign * i64::from(hours * 60 + minutes)))
}

/// The digits after the point of the seconds, as microseconds.
fn micros_of(part: &str) -> Option<i64> {
    let sound = !part.is_empty() && part.bytes().all(|b| b.is_ascii_digit());
    sound
        .then(|| format!("{part:0<6.6}").parse().ok())
        .flatten()
}

/// The moment `micros` (since 1970) in UTC: "2027-12-31T17:29:59Z", with a fraction only when it has one ("2027-12-31T17:29:59.5Z").
pub fn utc_text(micros: i64) -> String {
    let clock = iso_of(micros.div_euclid(SECOND)).replace("+00:00", "");
    let fraction = format!(".{:06}", micros.rem_euclid(SECOND));
    let fraction = fraction.trim_end_matches('0').trim_end_matches('.');
    format!("{clock}{fraction}Z")
}

/// A date in any form that a field takes ([`is_date`]) in UTC, as PostgreSQL reads it: a day is its first moment, a time without a zone is one in
/// UTC, and the leap second 60 is the first second of the next minute. None for any other text and for a moment outside the years 1 to 9999.
pub fn utc_of(text: &str) -> Option<String> {
    if !is_date(text) {
        return None;
    }
    let (day, time) = text.split_once(['T', 't', ' ']).unwrap_or((text, "00:00"));
    let (clock, zone) = time.split_at(time.find(['Z', 'z', '+', '-']).unwrap_or(time.len()));
    let (minute, seconds) = clock.split_at_checked(5)?;
    let (seconds, leap) = match seconds.strip_prefix(":60") {
        Some(fraction) => (format!(":59{fraction}"), SECOND),
        None if seconds.is_empty() => (":00".to_string(), 0),
        None => (seconds.to_string(), 0),
    };
    let zone = match zone.len() {
        0 => "Z".to_string(),
        3 => format!("{zone}:00"),
        5 => format!("{}:{}", &zone[..3], &zone[3..]),
        _ => zone.to_string(),
    };
    let micros = parse_rfc3339(&format!("{day}T{minute}{seconds}{zone}"))?;
    Some(utc_text(micros + leap)).filter(|utc| is_date(utc))
}

#[cfg(test)]
#[path = "instant_tests.rs"]
mod tests;
