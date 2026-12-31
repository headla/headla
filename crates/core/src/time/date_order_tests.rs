//! Tests of the order in which a locale writes the day, the month and the year.

use super::*;

#[test]
fn each_locale_has_the_order_its_people_write_a_day_in() {
    for (locale, want) in [
        ("en-US", DateOrder::Mdy),
        ("en", DateOrder::Mdy),
        ("en_US", DateOrder::Mdy),
        ("en-CA", DateOrder::Mdy),
        ("en-GB", DateOrder::Dmy),
        ("en-AU", DateOrder::Dmy),
        ("en-ZA", DateOrder::Ymd),
        ("de", DateOrder::Dmy),
        ("fr-FR", DateOrder::Dmy),
        ("ar", DateOrder::Dmy),
        ("pt-BR", DateOrder::Dmy),
        ("ja", DateOrder::Ymd),
        ("zh-Hant-TW", DateOrder::Ymd),
        ("sv-SE", DateOrder::Ymd),
    ] {
        assert_eq!(DateOrder::of(locale), want, "{locale}");
    }
}

#[test]
fn a_bare_language_gets_the_region_where_it_is_spoken_most() {
    for (locale, language, region) in [
        ("es", "es", "ES"),
        ("de", "de", "DE"),
        ("en", "en", "US"),
        ("es-MX", "es", "MX"),
        ("EN_gb", "en", "GB"),
        ("zh-Hant-TW", "zh", "TW"),
        ("xx", "xx", ""),
    ] {
        assert_eq!(
            language_and_region(locale),
            (language.to_string(), region.to_string()),
            "{locale}"
        );
    }
}

#[test]
fn three_numbers_are_a_day_only_in_the_order_given() {
    let day = |y, m, d| Date::new(y, m, d);
    assert_eq!(DateOrder::Dmy.day(3, 4, 2026), day(2026, 4, 3));
    assert_eq!(DateOrder::Mdy.day(3, 4, 2026), day(2026, 3, 4));
    assert_eq!(DateOrder::Ymd.day(2026, 4, 3), day(2026, 4, 3));
    // A day that does not exist in this order is no day: it is never read the other way.
    assert_eq!(DateOrder::Dmy.day(11, 29, 2026), None);
    assert_eq!(DateOrder::Mdy.day(29, 11, 2026), None);
}
