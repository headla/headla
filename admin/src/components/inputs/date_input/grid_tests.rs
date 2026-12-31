//! Tests of the calendar grid: the days of a month view, the keys, the limits, quick ranges.

use super::*;

fn d(y: i32, m: u32, day: u32) -> Date {
    Date::new(y, m, day).unwrap()
}

#[test]
fn a_month_view_has_six_weeks_that_start_on_the_week_start() {
    for start in [0, 1, 6] {
        let w = weeks(d(2026, 11, 26), start);
        assert_eq!(w.len(), 6);
        assert!(w.iter().all(|row| row.len() == 7));
        assert!(w.iter().all(|row| row[0].weekday() == start));
        let days: Vec<Date> = w.concat();
        assert!(days.windows(2).all(|p| p[1] == p[0].add_days(1)));
        assert!(days.contains(&d(2026, 11, 1)) && days.contains(&d(2026, 11, 30)));
    }
}

#[test]
fn november_2026_starts_on_a_sunday_or_monday_as_the_locale_says() {
    // 1 November 2026 is a Sunday.
    assert_eq!(weeks(d(2026, 11, 10), 0)[0][0], d(2026, 11, 1));
    assert_eq!(weeks(d(2026, 11, 10), 1)[0][0], d(2026, 10, 26));
}

#[test]
fn arrows_move_by_a_day_or_a_week() {
    let day = d(2026, 11, 26);
    assert_eq!(
        key_target(day, "ArrowRight", false, 1),
        Some(d(2026, 11, 27))
    );
    assert_eq!(
        key_target(day, "ArrowLeft", false, 1),
        Some(d(2026, 11, 25))
    );
    assert_eq!(key_target(day, "ArrowDown", false, 1), Some(d(2026, 12, 3)));
    assert_eq!(key_target(day, "ArrowUp", false, 1), Some(d(2026, 11, 19)));
}

#[test]
fn home_and_end_go_to_the_ends_of_the_week() {
    // Thursday 26 November 2026.
    let day = d(2026, 11, 26);
    assert_eq!(key_target(day, "Home", false, 0), Some(d(2026, 11, 22)));
    assert_eq!(key_target(day, "End", false, 0), Some(d(2026, 11, 28)));
    assert_eq!(key_target(day, "Home", false, 1), Some(d(2026, 11, 23)));
    assert_eq!(key_target(day, "End", false, 1), Some(d(2026, 11, 29)));
    assert_eq!(
        key_target(d(2026, 11, 22), "Home", false, 0),
        Some(d(2026, 11, 22))
    );
}

#[test]
fn page_keys_move_a_month_or_with_shift_a_year_keeping_the_day_number_when_it_exists() {
    let day = d(2026, 1, 31);
    assert_eq!(key_target(day, "PageDown", false, 0), Some(d(2026, 2, 28)));
    assert_eq!(key_target(day, "PageUp", false, 0), Some(d(2025, 12, 31)));
    assert_eq!(key_target(day, "PageDown", true, 0), Some(d(2027, 1, 31)));
    assert_eq!(
        key_target(d(2028, 2, 29), "PageUp", true, 0),
        Some(d(2027, 2, 28))
    );
    assert_eq!(key_target(day, "x", false, 0), None);
}

#[test]
fn limits_keep_days_inside() {
    let (min, max) = (Some(d(2026, 11, 10)), Some(d(2026, 11, 20)));
    assert!(allowed(d(2026, 11, 10), min, max));
    assert!(allowed(d(2026, 11, 20), min, max));
    assert!(!allowed(d(2026, 11, 9), min, max));
    assert!(!allowed(d(2026, 11, 21), min, max));
    assert!(allowed(d(1999, 1, 1), None, None));
    assert_eq!(clamp_day(d(2026, 11, 1), min, max), d(2026, 11, 10));
    assert_eq!(clamp_day(d(2026, 12, 1), min, max), d(2026, 11, 20));
}

#[test]
fn quick_ranges_count_from_today() {
    let r = quick_ranges(d(2026, 11, 26));
    let find = |name: &str| r.iter().find(|x| x.0 == name).map(|x| (x.1, x.2)).unwrap();
    assert_eq!(find("Today"), (d(2026, 11, 26), d(2026, 11, 26)));
    assert_eq!(find("Last 7 days"), (d(2026, 11, 20), d(2026, 11, 26)));
    assert_eq!(find("This month"), (d(2026, 11, 1), d(2026, 11, 30)));
    assert_eq!(find("Last month"), (d(2026, 10, 1), d(2026, 10, 31)));
    assert_eq!(find("Yesterday").0, d(2026, 11, 25));
}
