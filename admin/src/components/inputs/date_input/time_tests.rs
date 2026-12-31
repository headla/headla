//! Tests of the time and date-time values: joining, splitting, the keys.

use super::*;
use headla_core::time::Date;

#[test]
fn a_date_and_time_value_splits_and_joins_back() {
    for value in ["2026-11-26T09:30", "2026-01-05T00:00", "1999-12-31T23:59"] {
        let (date, time) = (date_of(value), time_of(value).unwrap().iso());
        assert_eq!(join(&date, &time), value);
    }
}

#[test]
fn now_is_the_day_and_the_time_in_the_zone_of_the_field() {
    // Outside the browser the clock is fixed: UTC is the start of 1970, the browser's day is 2026-11-26 (issue #250).
    use super::super::datetime::{day_for_time, limit_of, now_in, now_value};
    let now = |utc| now_value(utc, 0, None, None).unwrap_or_default();
    assert_eq!(now(true), "1970-01-01T00:00");
    assert_eq!(now(false), "2026-11-26T00:00");
    let (date, time) = (date_of(&now(true)), time_text(&now(true)));
    assert_eq!(join(&date, &time), now(true));
    // Review of #400: Now keeps to the step of the field and to the days it allows; outside them it gives nothing (and is disabled).
    let (day, at) = (Date::new(2026, 11, 26), Time::new(9, 38));
    let now_at = |step, lo: &str, hi: &str| {
        day.zip(at)
            .and_then(|(d, t)| now_in(d, t, step, limit_of(lo), limit_of(hi)))
    };
    assert_eq!(now_at(15, "", "").as_deref(), Some("2026-11-26T09:45"));
    assert_eq!(now_at(0, "", "").as_deref(), Some("2026-11-26T09:38"));
    let today = "2026-11-26";
    assert_eq!(
        now_at(15, today, today).as_deref(),
        Some("2026-11-26T09:45")
    );
    assert_eq!(now_at(15, "2026-12-01", ""), None);
    assert_eq!(now_at(15, "", "2026-11-25"), None);
    assert_eq!(now_value(true, 0, limit_of("2026-01-01"), None), None);
    // Review 1 of #429: a limit with a time keeps Now on that day at or after (before) it; no step there gives nothing.
    let at_eight = |step, lo: &str, hi: &str| {
        day.zip(Time::new(8, 0))
            .and_then(|(d, t)| now_in(d, t, step, limit_of(lo), limit_of(hi)))
    };
    let min = "2026-11-26T09:30";
    assert_eq!(at_eight(0, min, "").as_deref(), Some("2026-11-26T09:30"));
    assert_eq!(
        at_eight(15, "", "2026-11-26T07:50").as_deref(),
        Some("2026-11-26T07:45")
    );
    assert_eq!(at_eight(15, "2026-11-26T23:50", ""), None);
    assert_eq!(at_eight(15, "2026-11-26T09:31", "2026-11-26T09:44"), None);
    // A limit on another day leaves the time now as it is.
    assert_eq!(
        at_eight(0, "2026-11-25T09:30", "2026-11-27T07:00").as_deref(),
        Some("2026-11-26T08:00")
    );
    // A time picked while the date is empty goes on the day of the zone the field is read in: UTC is 1970-01-01 here, while the
    // browser's day is 2026-11-26 (review of #400).
    assert_eq!(day_for_time("", true), "1970-01-01");
    assert_eq!(day_for_time("", false), "2026-11-26");
    assert_eq!(day_for_time("2026-01-05", true), "2026-01-05");
}

#[test]
fn an_api_value_with_seconds_and_a_zone_keeps_its_date_and_minutes() {
    assert_eq!(date_of("2026-11-26T09:30:15Z"), "2026-11-26");
    assert_eq!(
        time_of("2026-11-26T09:30").map(Time::iso).as_deref(),
        Some("09:30")
    );
    assert_eq!(time_of("09:30").map(Time::iso).as_deref(), Some("09:30"));
}

#[test]
fn no_date_means_no_value_and_no_time_means_midnight() {
    assert_eq!(join("", "09:30"), "");
    assert_eq!(join("", ""), "");
    assert_eq!(join("2026-11-26", ""), "2026-11-26T00:00");
    assert_eq!(date_of(""), "");
    assert_eq!(time_of(""), None);
}

#[test]
fn arrow_keys_change_the_minute_and_page_keys_the_hour() {
    let t = Time::new(9, 59).unwrap();
    assert_eq!(key_time(t, "ArrowUp").unwrap().iso(), "10:00");
    assert_eq!(key_time(t, "ArrowDown").unwrap().iso(), "09:58");
    assert_eq!(key_time(t, "PageUp").unwrap().iso(), "10:59");
    assert_eq!(key_time(t, "PageDown").unwrap().iso(), "08:59");
    assert_eq!(
        key_time(Time::new(23, 30).unwrap(), "PageUp")
            .unwrap()
            .iso(),
        "00:30"
    );
    assert_eq!(key_time(t, "a"), None);
}

#[test]
fn a_part_that_is_not_valid_makes_a_value_that_is_never_a_date_and_time() {
    let wrong = join("28/11/2026", "09:30");
    assert_eq!(wrong, format!("28/11/2026{WRONG}09:30"));
    assert_eq!(date_of(&wrong), "28/11/2026");
    assert_eq!(time_text(&wrong), "09:30");
    let wrong = join("2026-11-28", "9x");
    assert_eq!(
        (date_of(&wrong).as_str(), time_text(&wrong).as_str()),
        ("2026-11-28", "9x")
    );
    // The text typed comes back exactly as it was typed, including a capital T.
    let wrong = join("Today", "");
    assert_eq!(
        (date_of(&wrong).as_str(), time_text(&wrong).as_str()),
        ("Today", "")
    );
    assert!(time_of(&wrong).is_none());
}

#[test]
fn a_good_value_shows_its_time_as_hh_mm() {
    assert_eq!(time_text("2026-11-28T09:30"), "09:30");
    assert_eq!(time_text(""), "");
    assert_eq!(date_of("2026-11-28T09:30"), "2026-11-28");
}

// The time picker (issue #250): these sit with the keys of the time box, which they extend.
use super::super::picker::{
    enter_picks, hour_allowed, limits_said, minutes, moved, now_allowed, step_of, with_hour,
};

#[test]
fn the_picker_offers_the_minutes_in_the_steps_the_field_allows() {
    assert_eq!(minutes(15), vec![0, 15, 30, 45]);
    assert_eq!(minutes(30), vec![0, 30]);
    assert_eq!(minutes(1).len(), 60);
    // No step, or one that does not divide an hour, is the default of 5 minutes.
    for none in [0, 7, 45] {
        assert_eq!(step_of(none), 5, "{none}");
    }
    assert_eq!(minutes(0).len(), 12);
}

#[test]
fn the_picker_keeps_to_the_limits_of_the_field() {
    let (lo, hi) = (Time::new(9, 30), Time::new(17, 0));
    assert!(
        !hour_allowed(8, 15, lo, hi) && hour_allowed(9, 15, lo, hi) && hour_allowed(17, 15, lo, hi)
    );
    assert!(!hour_allowed(18, 15, lo, hi) && hour_allowed(3, 15, None, None));
    // An hour keeps the minute that was there, or takes the first one of the hour that is allowed.
    let hour = |was, h, step, lo, hi| with_hour(was, h, step, lo, hi).map(Time::iso);
    assert_eq!(
        hour(Time::new(11, 45), 14, 15, lo, hi).as_deref(),
        Some("14:45")
    );
    assert_eq!(
        hour(Time::new(11, 0), 9, 15, lo, hi).as_deref(),
        Some("09:30")
    );
    assert_eq!(hour(None, 9, 5, None, None).as_deref(), Some("09:00"));
    // Review of #400: an hour is offered only when a minute on the step fits. From 09:50 in quarter hours, 9 has none (so nothing
    // before the limit is stored), while in 5-minute steps 09:50 itself fits.
    let from = Time::new(9, 50);
    assert!(!hour_allowed(9, 15, from, None) && hour_allowed(10, 15, from, None));
    assert!(hour_allowed(9, 5, from, None));
    assert_eq!(hour(None, 9, 15, from, None), None);
    assert_eq!(
        hour(Time::new(8, 0), 9, 5, from, None).as_deref(),
        Some("09:50")
    );
    // The limits are said under the box and in the picker (review of issue #250), so a Now that cannot be pressed is explained.
    assert_eq!(
        limits_said(lo, hi, 0).as_deref(),
        Some("Between 09:30 and 17:00")
    );
    assert_eq!(limits_said(lo, None, 0).as_deref(), Some("From 09:30"));
    assert_eq!(limits_said(None, hi, 0).as_deref(), Some("Until 17:00"));
    assert_eq!(limits_said(None, None, 0), None);
    // The step a field sets is said with the limits, or alone (second review of issue #250).
    assert_eq!(
        limits_said(lo, hi, 15).as_deref(),
        Some("Between 09:30 and 17:00, in 15-minute steps")
    );
    assert_eq!(
        limits_said(None, None, 15).as_deref(),
        Some("In 15-minute steps")
    );
    assert_eq!(limits_said(None, None, 1), None);
}

#[test]
fn now_gives_the_nearest_time_the_field_allows() {
    let at = |h, m| Time::new(h, m).unwrap();
    let (lo, hi) = (Time::new(8, 0), Time::new(18, 0));
    let now = |t, step, lo, hi| {
        now_allowed(t, step, lo, hi)
            .map(Time::iso)
            .unwrap_or_default()
    };
    // No step and no limits: the minute now, as it is.
    assert_eq!(now(at(9, 37), 0, None, None), "09:37");
    // A step rounds to the nearest one, never past the last of the day.
    assert_eq!(now(at(9, 37), 15, None, None), "09:30");
    assert_eq!(now(at(9, 38), 15, None, None), "09:45");
    assert_eq!(now(at(23, 55), 15, None, None), "23:45");
    // Outside the limits, the nearest limit (on a step) is taken: Now can be pressed whenever a step lies inside them (second review of issue #250).
    assert_eq!(now(at(6, 10), 15, lo, hi), "08:00");
    assert_eq!(now(at(21, 3), 15, lo, hi), "18:00");
    assert_eq!(
        now(at(6, 10), 0, Time::new(8, 10), Time::new(9, 50)),
        "08:10"
    );
    assert_eq!(
        now(at(6, 10), 15, Time::new(8, 10), Time::new(9, 50)),
        "08:15"
    );
    assert_eq!(
        now(at(22, 0), 15, Time::new(8, 10), Time::new(9, 50)),
        "09:45"
    );
    // Review of #400: when no step lies inside the limits, Now gives nothing and is disabled (09:50 to 09:55 in quarter hours).
    assert_eq!(
        now_allowed(at(9, 0), 15, Time::new(9, 50), Time::new(9, 55)),
        None
    );
    assert_eq!(now_allowed(at(9, 0), 15, Time::new(23, 50), None), None);
    assert_eq!(
        now(at(9, 0), 5, Time::new(9, 50), Time::new(9, 55)),
        "09:50"
    );
}

#[test]
fn arrow_keys_home_and_end_move_through_a_list_of_the_picker_past_what_cannot_be_chosen() {
    let ok = |i: usize| i != 2;
    assert_eq!(moved(5, 1, "ArrowDown", ok), Some(3));
    assert_eq!(moved(5, 3, "ArrowUp", ok), Some(1));
    assert_eq!(moved(5, 4, "ArrowDown", ok), Some(4));
    assert_eq!(moved(5, 3, "Home", |i| i > 0), Some(1));
    assert_eq!(moved(5, 0, "End", ok), Some(4));
    assert_eq!(moved(5, 0, "a", ok), None);
}

#[test]
fn enter_and_space_never_choose_a_minute_outside_the_limits() {
    // Review of #400: a click focuses a disabled option too, and a new hour can leave the focus on one; Enter does nothing there.
    let items = [(0, true), (15, false)];
    assert_eq!(enter_picks(&items, 0), Some(0));
    assert_eq!(enter_picks(&items, 1), None);
    assert_eq!(enter_picks(&items, 2), None);
}
