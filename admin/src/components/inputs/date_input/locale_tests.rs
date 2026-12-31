//! Tests of the date styles of locales: formatting, typed entry and the first day of the week.

use super::*;

fn d(y: i32, m: u32, day: u32) -> Date {
    Date::new(y, m, day).unwrap()
}

#[test]
fn each_locale_writes_the_same_day_in_its_own_order() {
    let day = d(2026, 11, 5);
    for (locale, want) in [
        ("en-US", "11/05/2026"),
        ("en", "11/05/2026"),
        ("en-GB", "05/11/2026"),
        ("de-DE", "05.11.2026"),
        ("de", "05.11.2026"),
        ("fr-FR", "05/11/2026"),
        ("nl-NL", "05-11-2026"),
        ("ja-JP", "2026/11/05"),
        ("sv-SE", "2026-11-05"),
        ("ko-KR", "2026.11.05"),
        ("pt-BR", "05/11/2026"),
        ("es", "05/11/2026"),
        ("es-MX", "05/11/2026"),
    ] {
        assert_eq!(format_date(day, style_of(locale)), want, "{locale}");
    }
}

#[test]
fn the_week_starts_on_the_day_of_the_region() {
    for (locale, want) in [
        ("en-US", 0),
        ("en", 0),
        ("en-GB", 1),
        ("de", 1),
        ("fr-FR", 1),
        ("ja", 0),
        ("pt-BR", 0),
        ("ar-EG", 6),
        ("he", 0),
        ("en-AU", 1),
        ("zh-CN", 1),
        ("es", 1),
        ("es-MX", 0),
    ] {
        assert_eq!(style_of(locale).week_start, want, "{locale}");
    }
}

#[test]
fn a_typed_date_is_read_in_the_order_of_the_locale() {
    let us = style_of("en-US");
    let de = style_of("de-DE");
    let jp = style_of("ja-JP");
    assert_eq!(parse_typed("11/05/2026", us), Some(d(2026, 11, 5)));
    assert_eq!(parse_typed("5.11.2026", de), Some(d(2026, 11, 5)));
    assert_eq!(parse_typed("05 11 2026", de), Some(d(2026, 11, 5)));
    assert_eq!(parse_typed("2026/11/5", jp), Some(d(2026, 11, 5)));
    // The same text means another day in another locale.
    assert_eq!(parse_typed("03/04/2026", us), Some(d(2026, 3, 4)));
    assert_eq!(
        parse_typed("03/04/2026", style_of("en-GB")),
        Some(d(2026, 4, 3))
    );
}

#[test]
fn the_iso_form_is_always_understood() {
    for locale in ["en-US", "de-DE", "ja-JP", "fr"] {
        assert_eq!(
            parse_typed("2026-11-05", style_of(locale)),
            Some(d(2026, 11, 5))
        );
    }
}

#[test]
fn bad_dates_are_refused() {
    let us = style_of("en-US");
    for bad in [
        "",
        "11/05",
        "13/05/2026",
        "02/30/2026",
        "11/05/26",
        "nov 5 2026",
        "11/05/2026/1",
        "a/b/c",
    ] {
        assert_eq!(parse_typed(bad, us), None, "{bad}");
    }
}

#[test]
fn what_a_locale_writes_it_reads_back() {
    for locale in [
        "en-US", "en-GB", "de-DE", "ja-JP", "sv-SE", "nl-NL", "ko-KR", "fr-FR",
    ] {
        let style = style_of(locale);
        for n in (0..30_000).step_by(517) {
            let day = Date::from_days(n);
            assert_eq!(
                parse_typed(&format_date(day, style), style),
                Some(day),
                "{locale} {day:?}"
            );
        }
    }
}

#[test]
fn digits_only_is_a_date_in_the_order_of_the_locale() {
    let (us, de, jp) = (style_of("en-US"), style_of("de-DE"), style_of("ja-JP"));
    assert_eq!(parse_typed("11282026", us), Some(d(2026, 11, 28)));
    assert_eq!(parse_typed("28112026", de), Some(d(2026, 11, 28)));
    assert_eq!(parse_typed("20261128", jp), Some(d(2026, 11, 28)));
    assert_eq!(parse_typed(" 05112026 ", de), Some(d(2026, 11, 5)));
    // In the wrong order it is not a day, and it is never turned into one.
    assert_eq!(parse_typed("28112026", us), None);
    for bad in ["2811202", "281120261", "28/11/2026x", "281120a6"] {
        assert_eq!(parse_typed(bad, de), None, "{bad}");
    }
}

#[test]
fn a_date_in_the_wrong_order_or_in_words_is_refused_not_repaired() {
    let us = style_of("en-US");
    for bad in [
        "28/11/2026",
        "28 Nov 2026",
        "today",
        "tomorrow",
        "2026/28/11",
    ] {
        assert_eq!(parse_typed(bad, us), None, "{bad}");
    }
}

#[test]
fn the_placeholder_shows_the_order() {
    assert_eq!(placeholder(style_of("en-US")), "mm/dd/yyyy");
    assert_eq!(placeholder(style_of("de")), "dd.mm.yyyy");
    assert_eq!(placeholder(style_of("ja")), "yyyy/mm/dd");
}

// Closest test: `the_placeholder_shows_the_order`; the words of the hint (day, month, year) follow the language of the admin (issue #238).
#[test]
fn the_hint_and_the_names_of_the_calendar_follow_the_language_of_the_admin() {
    let (tag, hint, month, weekday, short) = ("ar", "شهر/يوم/سنة", "نوفمبر", "الخميس", "خميس");
    crate::i18n::set_language(tag);
    assert_eq!(placeholder(style_of("en-US")), hint, "{tag}");
    assert_eq!(month_name("en-US", 11), month, "{tag}");
    assert_eq!(weekday_name("en-US", 4, "long"), weekday, "{tag}");
    assert_eq!(weekday_name("en-US", 4, "short"), short, "{tag}");
    crate::i18n::set_language("en");
    assert_eq!(weekday_name("en-US", 4, "short"), "Th");
}

#[test]
fn a_bare_language_gets_the_region_where_it_is_spoken_most() {
    // The table is browser-locale data, not the list of admin languages (issue #427): a bare `es` is Spain. Closest test:
    // the_week_starts_on_the_day_of_the_region; it cannot show this, as Spain and "no region" both start on Monday.
    for (locale, region) in [("es", "ES"), ("de", "DE"), ("en", "US"), ("es-MX", "MX")] {
        assert_eq!(parts(locale).1, region, "{locale}");
    }
}

// The closest test is `a_date_in_the_wrong_order_or_in_words_is_refused_not_repaired`; it covers the box that writes digits, this one the box that
// writes the month in words (issue #1519): its own text is the day it shows, also after an edit, and other text is read as before.
#[test]
fn a_box_with_the_month_in_words_takes_its_own_text_back() {
    use super::super::input::check_text;
    use crate::components::Check;
    let style = style_of("en-US");
    let check = |text: &str| check_text(text, style, (None, None), true);
    assert_eq!(check("Jan 4, 2027"), Check::Valid("2027-01-04".into()));
    assert_eq!(check("01/04/2027"), Check::Valid("2027-01-04".into()));
    assert_eq!(check("Jan 5, 2027"), Check::Valid("2027-01-05".into()));
    // An edit: the last character is deleted (the box passes the wrong text on as typed) and typed again.
    assert_eq!(check("Jan 4, 202"), Check::Invalid);
    assert_eq!(check("Jan 4, 2027"), Check::Valid("2027-01-04".into()));
    assert_eq!(check("Foo 4, 2027"), Check::Invalid);
}
