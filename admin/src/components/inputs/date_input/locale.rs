//! How a locale writes a date: the order of day, month and year, the separator, and which day
//! the week starts on. Dates are shown and typed this way and always stored as ISO 8601. The
//! choices come from the language and region of the browser (`en-US`, `de-DE`, `ja`); a language
//! without a region gets its usual region's style.

use headla_core::time::Date;

use headla_core::time::date_order::language_and_region as parts;
/// The order of the parts of a date, shared with the search of the server (`headla_core::time::DateOrder`).
pub use headla_core::time::DateOrder as Order;

/// How dates look in one locale.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct DateStyle {
    pub order: Order,
    pub sep: char,
    /// 0 for Sunday, 1 for Monday, 6 for Saturday.
    pub week_start: u32,
}

/// Regions where the week starts on Sunday.
const SUNDAY: [&str; 18] = [
    "US", "CA", "MX", "BR", "JP", "KR", "TW", "HK", "IL", "IN", "PH", "TH", "ZA", "PE", "CO", "VE",
    "SA", "PK",
];
/// Regions where it starts on Saturday.
const SATURDAY: [&str; 12] = [
    "AE", "AF", "BH", "DZ", "EG", "IQ", "IR", "JO", "KW", "LY", "OM", "QA",
];

/// The date style of a locale.
pub fn style_of(locale: &str) -> DateStyle {
    let (lang, region) = parts(locale);
    let order = Order::of(locale);
    let sep = match lang.as_str() {
        "de" | "ru" | "pl" | "cs" | "fi" | "nb" | "no" | "da" | "tr" | "uk" => '.',
        "nl" => '-',
        "ja" | "zh" | "ko" | "hu" => {
            if lang == "ja" || lang == "zh" {
                '/'
            } else {
                '.'
            }
        }
        "sv" | "lt" => '-',
        _ => '/',
    };
    let week_start = if SATURDAY.contains(&region.as_str()) {
        6
    } else if SUNDAY.contains(&region.as_str()) {
        0
    } else {
        1
    };
    DateStyle {
        order,
        sep,
        week_start,
    }
}

/// The date as the locale writes it: `11/26/2026`, `26.11.2026`, `2026/11/26`.
pub fn format_date(d: Date, style: DateStyle) -> String {
    let (y, m, day, s) = (
        format!("{:04}", d.y),
        format!("{:02}", d.m),
        format!("{:02}", d.d),
        style.sep,
    );
    match style.order {
        Order::Ymd if s == '-' => format!("{y}-{m}-{day}"),
        Order::Ymd => format!("{y}{s}{m}{s}{day}"),
        Order::Dmy => format!("{day}{s}{m}{s}{y}"),
        Order::Mdy => format!("{m}{s}{day}{s}{y}"),
    }
}

/// What to show as a placeholder: `mm/dd/yyyy`, `dd.mm.yyyy`, with the words of the language of the admin (day, month, year).
pub fn placeholder(style: DateStyle) -> String {
    let order = match style.order {
        Order::Ymd => ['y', 'm', 'd'],
        Order::Dmy => ['d', 'm', 'y'],
        Order::Mdy => ['m', 'd', 'y'],
    };
    crate::i18n::names::date_hint(order, style.sep)
}

/// Read a typed date: the ISO form of the API always works, else the locale's order with any
/// separators (`26.11.2026`, `26/11/2026`, `26 11 2026`) and a four-digit year. Eight digits (`26112026`) are
/// read in the locale's order. A date in another order or in words is not read: it is refused, never turned into another day.
pub fn parse_typed(s: &str, style: DateStyle) -> Option<Date> {
    let s = s.trim();
    if let Some(d) = Date::parse_iso(s) {
        return Some(d);
    }
    // Digits only (a phone's number pad has no separator): eight digits in the locale's order.
    if s.len() == 8 && s.bytes().all(|b| b.is_ascii_digit()) {
        let n = |range: std::ops::Range<usize>| s[range].parse::<u32>().ok();
        let (y, m, d) = match style.order {
            Order::Ymd => (n(0..4)?, n(4..6)?, n(6..8)?),
            Order::Dmy => (n(4..8)?, n(2..4)?, n(0..2)?),
            Order::Mdy => (n(4..8)?, n(0..2)?, n(2..4)?),
        };
        return Date::new(y as i32, m, d);
    }
    let nums: Vec<&str> = s
        .split(|c: char| !c.is_ascii_digit())
        .filter(|p| !p.is_empty())
        .collect();
    if nums.len() != 3 || s.chars().any(|c| c.is_alphabetic()) {
        return None;
    }
    let n = |i: usize| nums[i].parse::<u32>().ok();
    let (y, m, d) = match style.order {
        Order::Ymd => (n(0)?, n(1)?, n(2)?),
        Order::Dmy => (n(2)?, n(1)?, n(0)?),
        Order::Mdy => (n(2)?, n(0)?, n(1)?),
    };
    let year_at = match style.order {
        Order::Ymd => 0,
        _ => 2,
    };
    if nums[year_at].len() != 4 {
        return None;
    }
    Date::new(y as i32, m, d)
}

/// The language and region of the browser (`en-US` outside the browser).
pub fn browser_locale() -> String {
    crate::platform::locale::language("en-US")
}

/// The name of month `m` (1 to 12) in the locale: "November". The browser writes it; a browser that cannot gives the name of the
/// message file of the admin's language.
pub fn month_name(locale: &str, m: u32) -> String {
    browser_month(locale, m)
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| crate::i18n::names::month(m, true))
}

/// The name of weekday `wd` (0 for Sunday) in the locale, `long` ("Thursday") or `short` (the column head), with the same fallback.
pub fn weekday_name(locale: &str, wd: u32, style: &str) -> String {
    browser_weekday(locale, wd, style)
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| crate::i18n::names::weekday(wd, style == "long"))
}

#[cfg(target_arch = "wasm32")]
fn browser_month(locale: &str, m: u32) -> Option<String> {
    Some(crate::platform::locale::day_part(
        locale,
        (2026, m, 15),
        "month",
        "long",
    ))
}

#[cfg(target_arch = "wasm32")]
fn browser_weekday(locale: &str, wd: u32, style: &str) -> Option<String> {
    let day = Date {
        y: 2026,
        m: 11,
        d: 1,
    }
    .add_days(i64::from(wd));
    Some(crate::platform::locale::day_part(
        locale,
        (day.y as u32, day.m, day.d),
        "weekday",
        style,
    ))
}

/// Outside the browser (unit tests) there is no locale: the message files write the names.
#[cfg(not(target_arch = "wasm32"))]
fn browser_month(_: &str, _: u32) -> Option<String> {
    None
}

#[cfg(not(target_arch = "wasm32"))]
fn browser_weekday(_: &str, _: u32, _: &str) -> Option<String> {
    None
}

#[cfg(test)]
#[path = "locale_tests.rs"]
mod tests;
