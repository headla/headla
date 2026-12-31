//! Tests of the calendar arithmetic and the ISO 8601 reading and writing.

use super::*;

fn d(y: i32, m: u32, day: u32) -> Date {
    Date::new(y, m, day).unwrap()
}

#[test]
fn months_have_their_days_and_leap_years_follow_the_gregorian_rule() {
    assert_eq!(days_in_month(2026, 1), 31);
    assert_eq!(days_in_month(2026, 4), 30);
    assert_eq!(days_in_month(2026, 2), 28);
    assert_eq!(days_in_month(2028, 2), 29);
    assert_eq!(days_in_month(1900, 2), 28);
    assert_eq!(days_in_month(2000, 2), 29);
    assert!(Date::new(2026, 2, 29).is_none());
    assert!(Date::new(2026, 13, 1).is_none());
    assert!(Date::new(2026, 0, 1).is_none());
    assert!(Date::new(2026, 4, 31).is_none());
}

#[test]
fn days_since_1970_round_trip_across_centuries() {
    assert_eq!(d(1970, 1, 1).to_days(), 0);
    assert_eq!(d(2000, 3, 1).to_days(), 11_017);
    assert_eq!(d(1969, 12, 31).to_days(), -1);
    for n in (-800_000..800_000).step_by(997) {
        assert_eq!(Date::from_days(n).to_days(), n);
    }
    for (n, day) in [
        (0, "1970-01-01"),
        (59, "1970-03-01"),
        (19_723, "2024-01-01"),
        (20_512, "2026-02-28"),
    ] {
        assert_eq!(Date::from_days(n).iso(), day);
    }
}

#[test]
fn the_weekday_is_right_for_known_days() {
    // 0 is Sunday.
    assert_eq!(d(1970, 1, 1).weekday(), 4);
    assert_eq!(d(2026, 11, 26).weekday(), 4);
    assert_eq!(d(2000, 1, 1).weekday(), 6);
    assert_eq!(d(2024, 2, 29).weekday(), 4);
    assert_eq!(d(2026, 11, 29).weekday(), 0);
}

#[test]
fn moving_by_days_months_and_years_clamps_to_the_end_of_a_month() {
    assert_eq!(d(2026, 12, 31).add_days(1), d(2027, 1, 1));
    assert_eq!(d(2026, 3, 1).add_days(-1), d(2026, 2, 28));
    assert_eq!(d(2026, 1, 31).add_months(1), d(2026, 2, 28));
    assert_eq!(d(2028, 1, 31).add_months(1), d(2028, 2, 29));
    assert_eq!(d(2026, 11, 26).add_months(2), d(2027, 1, 26));
    assert_eq!(d(2026, 1, 15).add_months(-2), d(2025, 11, 15));
    assert_eq!(d(2028, 2, 29).add_years(1), d(2029, 2, 28));
    assert_eq!(d(2028, 2, 29).add_years(-4), d(2024, 2, 29));
}

#[test]
fn iso_dates_are_read_exactly_and_written_back_the_same() {
    assert_eq!(Date::parse_iso("2026-11-26"), Some(d(2026, 11, 26)));
    assert_eq!(d(2026, 1, 5).iso(), "2026-01-05");
    for bad in [
        "",
        "2026-1-5",
        "26-11-26",
        "2026-11-26T09:00",
        "2026-02-30",
        "2026/11/26",
        "abc",
    ] {
        assert_eq!(Date::parse_iso(bad), None, "{bad}");
    }
    for n in (0..60_000).step_by(311) {
        let day = Date::from_days(n);
        assert_eq!(Date::parse_iso(&day.iso()), Some(day));
    }
}

#[test]
fn times_are_read_in_the_usual_forms_and_written_as_hh_mm() {
    for (typed, want) in [
        ("9:30", (9, 30)),
        ("09:30", (9, 30)),
        ("0930", (9, 30)),
        ("23:59:59", (23, 59)),
        (" 00:00 ", (0, 0)),
    ] {
        assert_eq!(Time::parse(typed), Time::new(want.0, want.1), "{typed}");
    }
    for bad in ["", "24:00", "12:60", "9", "12:5", "ab:cd", "123456"] {
        assert_eq!(Time::parse(bad), None, "{bad}");
    }
    assert_eq!(Time::new(9, 5).unwrap().iso(), "09:05");
}

#[test]
fn minutes_wrap_around_midnight() {
    let t = Time::new(23, 50).unwrap();
    assert_eq!(t.add_minutes(15).iso(), "00:05");
    assert_eq!(Time::new(0, 5).unwrap().add_minutes(-10).iso(), "23:55");
    assert_eq!(t.add_minutes(60).iso(), "00:50");
}
