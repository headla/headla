//! Typing a time (issue #254): the forms people write are read (`14:45`, `9:30`, `930`, `0930`, `9`, `9pm`, `9:30 pm`, `9.30`), and
//! text that is none of them is refused: it is never turned into another time. Digits only is enough, so a phone's number pad
//! (which has no colon) types a time. Pure code, unit-tested.

use headla_core::time::Time;

/// The text without its `am` or `pm`, and which it was (`true` for pm); the text as it is when it has neither.
fn meridiem(t: &str) -> (&str, Option<bool>) {
    for (suffix, pm) in [("a.m.", false), ("p.m.", true), ("am", false), ("pm", true)] {
        if let Some(rest) = t.strip_suffix(suffix) {
            return (rest.trim_end(), Some(pm));
        }
    }
    (t, None)
}

fn digits(t: &str, len: std::ops::RangeInclusive<usize>) -> Option<u32> {
    (len.contains(&t.len()) && t.bytes().all(|b| b.is_ascii_digit()))
        .then(|| t.parse().ok())
        .flatten()
}

/// The hour and the minute of `930`, `9:30` or `9.30:15`.
fn hour_and_minute(body: &str) -> Option<(u32, u32)> {
    if body.contains([':', '.']) {
        let parts: Vec<&str> = body.split([':', '.']).collect();
        if !(2..=3).contains(&parts.len()) {
            return None;
        }
        if let Some(seconds) = parts.get(2) {
            digits(seconds, 2..=2).filter(|s| *s < 60)?;
        }
        return Some((digits(parts[0], 1..=2)?, digits(parts[1], 2..=2)?));
    }
    match body.len() {
        1 | 2 => Some((digits(body, 1..=2)?, 0)),
        3 => Some((digits(&body[..1], 1..=1)?, digits(&body[1..], 2..=2)?)),
        4 => Some((digits(&body[..2], 2..=2)?, digits(&body[2..], 2..=2)?)),
        _ => None,
    }
}

/// Read a typed time of day; None for anything else (no letters but `am` and `pm`, hours 0 to 23 or 1 to 12 with `am` or `pm`,
/// minutes 0 to 59).
pub fn parse_clock(text: &str) -> Option<Time> {
    let lower = text.trim().to_lowercase();
    let (body, pm) = meridiem(&lower);
    if body.is_empty() || body.chars().any(|c| c.is_alphabetic()) {
        return None;
    }
    let (hour, minute) = hour_and_minute(body)?;
    let hour = match pm {
        None => hour,
        Some(_) if !(1..=12).contains(&hour) => return None,
        Some(false) => hour % 12,
        Some(true) => hour % 12 + 12,
    };
    Time::new(hour, minute)
}

#[cfg(test)]
#[path = "clock_tests.rs"]
mod tests;
