//! The order in which a locale writes the day, the month and the year (`dmy`, `mdy` or `ymd`), once for the admin and the server: the date
//! inputs of the admin show and read days in it, and the search of a list reads a typed day in it (issue #292). The order comes from the
//! language and region of a locale (`en-US`, `de`, `ja`); a language without a region gets the region where it is spoken most.

use super::civil::Date;

/// The order of the parts of a day as a person writes it.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum DateOrder {
    /// Year, month, day (`2026/11/29`). Also the order to use when the person's order is not known: then a day with the year last is not
    /// read, as its first number could be the day or the month.
    #[default]
    Ymd,
    /// Day, month, year (`29/11/2026`).
    Dmy,
    /// Month, day, year (`11/29/2026`).
    Mdy,
}

/// Languages that write the year first.
const YEAR_FIRST: [&str; 8] = ["ja", "zh", "ko", "sv", "hu", "lt", "fa", "mn"];
/// Regions where English writes the month first.
const MONTH_FIRST_REGIONS: [&str; 4] = ["US", "PH", "CA", "FM"];
/// Where a bare language is spoken most. Data about locales, not the list of the admin's own languages.
const REGION_OF: [(&str, &str); 12] = [
    ("en", "US"),
    ("ja", "JP"),
    ("ko", "KR"),
    ("zh", "CN"),
    ("pt", "BR"),
    ("de", "DE"),
    ("es", "ES"),
    ("fr", "FR"),
    ("he", "IL"),
    ("ar", "EG"),
    ("hi", "IN"),
    ("th", "TH"),
];

/// Split `en-US`, `en_GB` or `de` into the language (lower case) and the region (upper case; the region where a bare language is spoken
/// most, or empty when that is not known).
pub fn language_and_region(locale: &str) -> (String, String) {
    let mut it = locale.split(['-', '_']);
    let lang = it.next().unwrap_or("").to_lowercase();
    let region = it
        .find(|p| p.len() == 2)
        .map(str::to_uppercase)
        .or_else(|| {
            REGION_OF
                .iter()
                .find(|(l, _)| *l == lang)
                .map(|(_, r)| r.to_string())
        })
        .unwrap_or_default();
    (lang, region)
}

impl DateOrder {
    /// The order a locale writes a day in.
    pub fn of(locale: &str) -> DateOrder {
        let (lang, region) = language_and_region(locale);
        if YEAR_FIRST.contains(&lang.as_str()) {
            DateOrder::Ymd
        } else if lang == "en" && MONTH_FIRST_REGIONS.contains(&region.as_str()) {
            DateOrder::Mdy
        } else if lang == "en" && region == "ZA" {
            DateOrder::Ymd
        } else {
            DateOrder::Dmy
        }
    }

    /// The day of three numbers written in this order, or None when they are no day in it (never read in another order).
    pub fn day(self, first: u32, second: u32, third: u32) -> Option<Date> {
        let year = |n: u32| i32::try_from(n).ok();
        match self {
            DateOrder::Ymd => Date::new(year(first)?, second, third),
            DateOrder::Dmy => Date::new(year(third)?, second, first),
            DateOrder::Mdy => Date::new(year(third)?, first, second),
        }
    }
}

#[cfg(test)]
#[path = "date_order_tests.rs"]
mod tests;
