//! Dates and times the way a person reads them: "25 Nov 2026 at 09:17" in the reader's language instead of
//! "2026-11-25T09:17:59.123456+00:00", "2 days ago", and the full time for a tooltip. A stamp that is not
//! UTC is not read (`headla_core::time::parse_iso`), so a value is never shown at the wrong time. The
//! language, the zone and "now" come from the [`FormatEnv`]; outside the browser (unit tests) the English
//! form in UTC is written.

use headla_core::presentation::FormatEnv;
use headla_core::time::{ago, epoch, parse_iso, Stamp};

/// What a formatted date shows.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Style {
    Date,
    Time,
    DateTime,
}

impl Style {
    pub fn from_name(name: &str) -> Style {
        match name {
            "date" => Style::Date,
            "time" => Style::Time,
            _ => Style::DateTime,
        }
    }
}

/// The browser's locale format of an instant, in the reader's time zone.
#[cfg(target_arch = "wasm32")]
fn locale(iso: &str, fields: &[(&str, &str)], env: &FormatEnv) -> Option<String> {
    crate::platform::locale::date_time(iso, fields, &env.locale, &env.zone.name)
}

/// Outside the browser (unit tests) there is no locale: the caller writes the English form.
#[cfg(not(target_arch = "wasm32"))]
fn locale(_: &str, _: &[(&str, &str)], _: &FormatEnv) -> Option<String> {
    None
}

/// How the browser writes the month: short ("Dec"), except where the language writes the whole name (where its short names are signs, issue #1519).
fn month_style() -> &'static str {
    if super::names::month_whole() {
        "long"
    } else {
        "short"
    }
}

/// The day of a timestamp in the reader's language ("Dec 2, 2026"), in English when the browser cannot write it.
fn day_of(s: &str, stamp: &Stamp, env: &FormatEnv) -> String {
    locale(
        s,
        &[
            ("day", "numeric"),
            ("month", month_style()),
            ("year", "numeric"),
        ],
        env,
    )
    .unwrap_or_else(|| super::names::day(stamp))
}

/// The clock of a moment without its zone ("16:35"), in the reader's language.
fn bare_clock(s: &str, stamp: &Stamp, env: &FormatEnv) -> String {
    locale(s, &[("hour", "2-digit"), ("minute", "2-digit")], env)
        .unwrap_or_else(|| stamp.english_clock())
}

/// The short name of the zone a moment is read in ("UTC", "GMT+1") in the reader's language; without the browser the zone's offset is
/// written ("UTC+06:30").
fn zone_text(s: &str, env: &FormatEnv) -> String {
    zone_of(s, env).unwrap_or_else(|| env.zone.short())
}

#[cfg(target_arch = "wasm32")]
fn zone_of(s: &str, env: &FormatEnv) -> Option<String> {
    crate::platform::time::zone_label(s, &env.locale, &env.zone.name)
}

#[cfg(not(target_arch = "wasm32"))]
fn zone_of(_: &str, _: &FormatEnv) -> Option<String> {
    None
}

/// The text of a moment with its zone joined to the finished text, after the whole time ("25 Nov 2026 at 09:17 UTC", "25 نوفمبر 2026 في
/// 09:17 UTC", issue #1361): the zone is never put between the parts of the browser's formatter or inside the sentence of the
/// language. No direction mark is written: in a right-to-left paragraph the clock and the zone are two runs, so the zone stands at the
/// left end of the text, after the whole time, where a right-to-left reader ends the line. `time`, `time_halves`, `exact_halves` and
/// `exact_text` join their zone here; only the note under a date box (`presentation/shared/own_zone.rs`) has its zone in its own sentence.
fn with_zone(sentence: &str, zone: &str) -> String {
    format!("{sentence} {zone}")
}

/// The sentence of a moment without its zone: the day, "at" and the clock ("Dec 2, 2026 at 16:35").
fn at_time(s: &str, stamp: &Stamp, clock: &str, env: &FormatEnv) -> String {
    let date = day_of(s, stamp, env);
    crate::i18n::t!("common-date-at-time", date = date, time = clock)
}

/// `s` as a readable time: the day, "at", the clock without seconds and the zone ("Dec 2, 2026 at 16:35 UTC", issue #341; the tooltip
/// has the full time), or None when it is not a timestamp. The zone is joined by `with_zone`, as in [`exact_text`] (review of issue
/// #109: the same time reads the same in a list, a panel and a form).
pub fn time(s: &str, env: &FormatEnv) -> Option<String> {
    let stamp = parse_iso(s)?;
    let sentence = at_time(s, &stamp, &bare_clock(s, &stamp, env), env);
    Some(with_zone(&sentence, &zone_text(s, env)))
}

/// `time` in two parts that each stay on one line: what comes before the clock ("Dec 2, 2026 at") and the clock with its zone
/// ("16:35 UTC"). A narrow phone card breaks a moment only between them, so its value stays in the value column (review 2 of issue
/// #109). None when `s` is not a timestamp.
pub fn time_halves(s: &str, env: &FormatEnv) -> Option<(String, String)> {
    let stamp = parse_iso(s)?;
    Some(halves(s, &stamp, &bare_clock(s, &stamp, env), env))
}

/// The two parts of a moment that shows `clock`. The clock is found in the sentence before the zone is joined, so a zone whose offset has the
/// same digits ("GMT+10:30" at 10:30) is never split.
fn halves(s: &str, stamp: &Stamp, clock: &str, env: &FormatEnv) -> (String, String) {
    let (sentence, zone) = (at_time(s, stamp, clock, env), zone_text(s, env));
    match sentence.rfind(clock) {
        Some(0) | None => (with_zone(&sentence, &zone), String::new()),
        Some(at) => (
            sentence[..at].trim_end().to_string(),
            with_zone(&sentence[at..], &zone),
        ),
    }
}

/// The end of a token or any moment that must be read exactly: as `time_halves`, but a moment that has seconds (and, with `fraction_too`, a fraction
/// of a second) shows them in its clock ("10:00:59.25 UTC"), so it never reads as the minute before (issue #1519). A moment on the minute reads as
/// every other ("Dec 2, 2026 at 16:35 UTC").
pub fn exact_halves(s: &str, env: &FormatEnv, fraction_too: bool) -> Option<(String, String)> {
    let stamp = parse_iso(s)?;
    let fraction = fraction_of(s).filter(|_| fraction_too);
    if stamp.second == 0 && fraction.is_none() {
        return time_halves(s, env);
    }
    let mut fields = vec![
        ("hour", "2-digit"),
        ("minute", "2-digit"),
        ("second", "2-digit"),
    ];
    if let Some(n) = fraction.as_deref().map(fraction_digits) {
        // The browser puts the fraction beside the seconds, in the digits and with the separator of the language.
        fields.push(("fractionalSecondDigits", n));
    }
    let clock = locale(s, &fields, env).unwrap_or_else(|| {
        let shown = fraction.as_deref().map(|f| &f[..f.len().min(3)]);
        format!(
            "{}:{:02}{}",
            stamp.english_clock(),
            stamp.second,
            shown.map_or(String::new(), |f| format!(".{f}"))
        )
    });
    Some(halves(s, &stamp, &clock, env))
}

/// `exact_halves` as one text.
pub fn exact_moment(s: &str, env: &FormatEnv) -> Option<String> {
    let (day, clock) = exact_halves(s, env, true)?;
    Some(format!("{day} {clock}").trim().to_string())
}

/// Every part of a moment: as `exact_moment`, and the full time for a fraction with more places than the browser can write.
pub fn whole(s: &str, env: &FormatEnv) -> Option<String> {
    match fraction_of(s) {
        Some(fraction) if fraction.len() > 3 => full(s),
        _ => exact_moment(s, env),
    }
}

/// How many places of the fraction the browser is asked for: what the value has, up to the three that it can write.
fn fraction_digits(fraction: &str) -> &'static str {
    match fraction.len() {
        1 => "1",
        2 => "2",
        _ => "3",
    }
}

/// The full time for a tooltip: ISO 8601 with the offset of its own instant and the zone's name, in the reader's time zone
/// ("2026-11-25T10:17:59+01:00 Europe/Berlin", issue #109), and the fraction of the second when the value has one
/// ("…:59.25+01:00", issue #1519). None when `s` is not a timestamp.
pub fn full(s: &str) -> Option<String> {
    parse_iso(s)?;
    let (stamp, zone) = crate::platform::time::local_clock(s, &super::zone::zone_name())?;
    let text = zone.stamp_text(&stamp).trim().to_string();
    Some(match (fraction_of(s), text.is_char_boundary(19)) {
        (Some(part), true) => format!("{}.{part}{}", &text[..19], &text[19..]),
        _ => text,
    })
}

/// The digits after the point of the seconds of `s`, without the zeros at the end; None when there are none or all are zero.
fn fraction_of(s: &str) -> Option<String> {
    let (_, after) = s.split_once('.')?;
    let digits: String = after.chars().take_while(char::is_ascii_digit).collect();
    let digits = digits.trim_end_matches('0');
    (!digits.is_empty()).then(|| digits.to_string())
}

/// The exact time for the right panel, read as a person reads it: the date, the clock with seconds and the zone's name
/// ("Dec 5, 2026, 08:20:02 UTC"; another zone adds its offset, see [`exact_text`]). No ISO form, so no "Z" next to "UTC". None when
/// `s` is not a timestamp.
pub fn exact(s: &str, env: &FormatEnv) -> Option<String> {
    let stamp = parse_iso(s)?;
    let (_, zone) = crate::platform::time::local_clock(s, &env.zone.name)?;
    let day = day_of(s, &stamp, env);
    let clock = locale(
        s,
        &[
            ("hour", "2-digit"),
            ("minute", "2-digit"),
            ("second", "2-digit"),
        ],
        env,
    )
    .unwrap_or_else(|| format!("{}:{:02}", stamp.english_clock(), stamp.second));
    Some(exact_text(&day, &clock, &zone))
}

/// The exact time from its day, its clock and the zone with the offset of that instant: "25 Oct 2026, 02:30:00 Europe/Berlin
/// (UTC+02:00)", so the hour that happens twice in autumn reads as two times (review of #109); UTC is said by its name alone.
pub fn exact_text(day: &str, clock: &str, zone: &headla_core::time::Zone) -> String {
    let named = if zone.name == "UTC" {
        zone.name.clone()
    } else {
        zone.label()
    };
    let sentence = crate::i18n::t!("common-date-exact", date = day, time = clock);
    with_zone(&sentence, &named).trim().to_string()
}

/// The parts of a date the browser is asked to write (`("day", "numeric")` ...).
type Fields<'a> = &'a [(&'a str, &'a str)];

/// The date, the time or both of a timestamp, in the reader's language and time zone.
pub fn formatted(iso: &str, style: Style, env: &FormatEnv) -> Option<String> {
    let t = parse_iso(iso)?;
    // A date and a time read as a sentence with its zone: "25 Nov 2026 at 09:17 UTC" (issue #341), in the words of the language.
    if style == Style::DateTime {
        return time(iso, env);
    }
    let date = [
        ("day", "numeric"),
        ("month", month_style()),
        ("year", "numeric"),
    ];
    let (fields, fallback): (Fields, fn(&Stamp) -> String) = match style {
        Style::Time => (
            &[("hour", "2-digit"), ("minute", "2-digit")],
            Stamp::english_clock,
        ),
        _ => (&date, super::names::day),
    };
    // The browser writes it when it can; when it cannot, the names of the admin language do (never the raw ISO text).
    Some(locale(iso, fields, env).unwrap_or_else(|| fallback(&t)))
}

/// A calendar day (`2027-01-04`, no time, no zone) written as every date is ("Jan 4, 2027"), whatever zone the reader is in: the day is read at noon UTC
/// in UTC, so no zone moves it to the day before or after (issue #1519). It is always a day of the Gregorian calendar, also when the browser is set to
/// another one: the date box reads this text back, and the year 2570 of the Buddhist calendar would be read as 2570. None when `day` is not a day.
pub fn calendar_day(day: &str, env: &FormatEnv) -> Option<String> {
    let iso = format!("{day}T12:00:00Z");
    let stamp = parse_iso(&iso)?;
    let mut utc = env.clone();
    utc.zone = headla_core::time::Zone::utc();
    let fields = [
        ("calendar", "gregory"),
        ("day", "numeric"),
        ("month", month_style()),
        ("year", "numeric"),
    ];
    Some(locale(&iso, &fields, &utc).unwrap_or_else(|| super::names::day(&stamp)))
}

/// "2 days ago" for a timestamp, or None when it is not one.
pub fn relative(iso: &str, env: &FormatEnv) -> Option<String> {
    epoch(iso).map(|then| ago(env.now_secs(), then))
}

#[cfg(test)]
#[path = "dates_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "dates_zone_tests.rs"]
mod zone_tests;
