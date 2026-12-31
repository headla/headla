//! The clock and the time zone of the browser: today's date, the current moment, the zone, and an instant
//! taken apart in a zone (the browser's, or the one the person or the project chose, issue #109). Outside the browser (unit tests)
//! there is no clock and no zone database: the answers that exist there are fixed (UTC, 2026-11-26), as the code that was moved here
//! gave them.

use headla_core::time::{stamp_of, Date, Stamp, Time, Zone};

/// Milliseconds since 1970 (0 outside the browser).
#[cfg(target_arch = "wasm32")]
pub fn now_ms() -> f64 {
    js_sys::Date::now()
}

#[cfg(not(target_arch = "wasm32"))]
pub fn now_ms() -> f64 {
    0.0
}

/// The current moment in UTC.
pub fn now() -> Stamp {
    stamp_of((now_ms() / 1000.0) as i64)
}

/// The day and the time of day now in the zone `zone` (None: UTC): what Today and Now put in, and the day a filter's quick ranges
/// count from (issues #250 and #109). A zone the browser does not know reads as UTC. Outside the browser (unit tests) the clock is
/// fixed: UTC is the start of 1970, any zone's day is 2026-11-26 at 00:00.
pub fn clock_now(zone: Option<&str>) -> (Date, Time) {
    let stamp = match zone {
        Some(z) => zoned_now(z),
        None => now(),
    };
    let day = Date::new(stamp.year as i32, stamp.month, stamp.day).unwrap_or(Date {
        y: 1970,
        m: 1,
        d: 1,
    });
    (
        day,
        Time::new(stamp.hour, stamp.minute).unwrap_or(Time { h: 0, mi: 0 }),
    )
}

/// The clock now in `zone` (UTC when the browser does not know it).
#[cfg(target_arch = "wasm32")]
fn zoned_now(zone: &str) -> Stamp {
    wall_clock(&js_sys::Date::new_0(), zone).unwrap_or_else(now)
}

#[cfg(not(target_arch = "wasm32"))]
fn zoned_now(_zone: &str) -> Stamp {
    Stamp {
        year: 2026,
        month: 11,
        day: 26,
        hour: 0,
        minute: 0,
        second: 0,
    }
}

/// The name of the browser's zone (`Europe/Berlin`), looked up once and kept by its one name: Chromium says `Asia/Rangoon` for
/// `Asia/Yangon` (issue #109).
#[cfg(target_arch = "wasm32")]
pub fn zone_name() -> String {
    thread_local! {
        static NAME: String = {
            let options = js_sys::Intl::DateTimeFormat::new(&js_sys::Array::new(), &js_sys::Object::new())
                .resolved_options();
            let raw = js_sys::Reflect::get(&options, &"timeZone".into())
                .ok()
                .and_then(|v| v.as_string())
                .unwrap_or_default();
            headla_core::time::zones::canonical(&raw).map_or(raw, String::from)
        };
    }
    NAME.with(String::clone)
}

/// Outside the browser the zone is UTC.
#[cfg(not(target_arch = "wasm32"))]
pub fn zone_name() -> String {
    "UTC".into()
}

/// The instant `iso` (UTC) in the zone `zone`: its clock there and the zone with the offset it had at that instant, so a summer time
/// and a winter time of one zone each get their own; None when it is not a UTC timestamp or the browser does not know the zone.
#[cfg(target_arch = "wasm32")]
pub fn local_clock(iso: &str, zone: &str) -> Option<(Stamp, Zone)> {
    let instant = headla_core::time::parse_iso(iso)?;
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_str(iso));
    // A text JS cannot read is an Invalid Date, and formatting one throws: it is no time, never a trap (review of #109).
    if date.get_time().is_nan() {
        return None;
    }
    let wall = wall_clock(&date, zone)?;
    Some((wall, Zone::at(zone, &instant, &wall)?))
}

/// Outside the browser (unit tests) the clock is UTC.
#[cfg(not(target_arch = "wasm32"))]
pub fn local_clock(iso: &str, _zone: &str) -> Option<(Stamp, Zone)> {
    headla_core::time::parse_iso(iso).map(|t| (t, Zone::utc()))
}

/// A date format of the browser for `language` with `options`; None when the browser refuses them (an unknown zone throws, and the
/// throw is caught here, as a constructor called through `Reflect` reports it).
#[cfg(target_arch = "wasm32")]
fn date_format(language: &str, options: &js_sys::Object) -> Option<js_sys::Intl::DateTimeFormat> {
    use wasm_bindgen::JsCast;
    let intl = js_sys::Reflect::get(&js_sys::global(), &"Intl".into()).ok()?;
    let class: js_sys::Function = js_sys::Reflect::get(&intl, &"DateTimeFormat".into())
        .ok()?
        .dyn_into()
        .ok()?;
    let args = js_sys::Array::of2(&js_sys::Array::of1(&language.into()), options);
    Some(
        js_sys::Reflect::construct(&class, &args)
            .ok()?
            .unchecked_into(),
    )
}

/// The short name of `zone` at the instant `iso` as the browser writes it in `language` ("UTC", "GMT+1"), the part `timeZoneName` of its
/// format; None when it is not a date or the browser writes none (issue #1361).
#[cfg(target_arch = "wasm32")]
pub fn zone_label(iso: &str, language: &str, zone: &str) -> Option<String> {
    let date = js_sys::Date::new(&wasm_bindgen::JsValue::from_str(iso));
    if date.get_time().is_nan() {
        return None;
    }
    let options = js_sys::Object::new();
    js_sys::Reflect::set(&options, &"timeZone".into(), &zone.into()).ok()?;
    js_sys::Reflect::set(&options, &"hour".into(), &"numeric".into()).ok()?;
    js_sys::Reflect::set(&options, &"timeZoneName".into(), &"short".into()).ok()?;
    date_format(language, &options)?
        .format_to_parts(&date)
        .iter()
        .find_map(|p| {
            let kind = js_sys::Reflect::get(&p, &"type".into()).ok()?.as_string()?;
            let value = js_sys::Reflect::get(&p, &"value".into())
                .ok()?
                .as_string()?;
            (kind == "timeZoneName").then_some(value)
        })
}

/// A date format of the browser that writes the clock in `zone` as numbers (24-hour), kept for the last zone asked for; None when the
/// browser does not know the zone (it throws, and the throw is caught here).
#[cfg(target_arch = "wasm32")]
fn clock_format(zone: &str) -> Option<js_sys::Intl::DateTimeFormat> {
    thread_local! {
        static LAST: std::cell::RefCell<Option<(String, js_sys::Intl::DateTimeFormat)>> = const { std::cell::RefCell::new(None) };
    }
    if let Some(kept) = LAST.with(|l| {
        l.borrow()
            .as_ref()
            .filter(|(z, _)| z == zone)
            .map(|(_, f)| f.clone())
    }) {
        return Some(kept);
    }
    let options = js_sys::Object::new();
    js_sys::Reflect::set(&options, &"timeZone".into(), &zone.into()).ok()?;
    js_sys::Reflect::set(&options, &"hourCycle".into(), &"h23".into()).ok()?;
    for key in ["year", "month", "day", "hour", "minute", "second"] {
        js_sys::Reflect::set(&options, &key.into(), &"numeric".into()).ok()?;
    }
    let format = date_format("en-US", &options)?;
    LAST.with(|l| *l.borrow_mut() = Some((zone.to_string(), format.clone())));
    Some(format)
}

/// The clock of `date` in `zone`, read from the parts the browser's date format writes.
#[cfg(target_arch = "wasm32")]
fn wall_clock(date: &js_sys::Date, zone: &str) -> Option<Stamp> {
    let parts: Vec<(String, u32)> = clock_format(zone)?
        .format_to_parts(date)
        .iter()
        .filter_map(|p| {
            let kind = js_sys::Reflect::get(&p, &"type".into()).ok()?.as_string()?;
            let value = js_sys::Reflect::get(&p, &"value".into())
                .ok()?
                .as_string()?;
            Some((kind, value.parse().ok()?))
        })
        .collect();
    let part = |kind: &str| parts.iter().find(|(k, _)| k == kind).map(|(_, v)| *v);
    Some(Stamp {
        year: part("year")?,
        month: part("month")?,
        day: part("day")?,
        hour: part("hour")? % 24,
        minute: part("minute")?,
        second: part("second")?,
    })
}

/// Does the browser know the zone `zone`? (A browser with an older zone database may not know a newer name.)
#[cfg(target_arch = "wasm32")]
pub fn knows(zone: &str) -> bool {
    clock_format(zone).is_some()
}

/// Outside the browser every zone is taken as known (and read as UTC).
#[cfg(not(target_arch = "wasm32"))]
pub fn knows(_zone: &str) -> bool {
    true
}

/// The zone `zone` now (UTC outside the browser, or when the browser does not know it).
pub fn zone_now(zone: &str) -> Zone {
    local_clock(&headla_core::time::iso_of((now_ms() / 1000.0) as i64), zone)
        .map_or_else(Zone::utc, |(_, z)| z)
}
