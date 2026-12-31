//! Typed times: the forms people write, and the text that is refused and never turned into another time.

use super::*;

fn t(text: &str) -> Option<String> {
    parse_clock(text).map(Time::iso)
}

#[test]
fn the_common_forms_of_a_time_are_read() {
    for (typed, want) in [
        ("14:45", "14:45"),
        ("9:30", "09:30"),
        ("09:30", "09:30"),
        ("930", "09:30"),
        ("0930", "09:30"),
        ("1445", "14:45"),
        ("9", "09:00"),
        ("09", "09:00"),
        ("14", "14:00"),
        ("0", "00:00"),
        ("00:00", "00:00"),
        ("23:59", "23:59"),
        ("9.30", "09:30"),
        ("9:30:15", "09:30"),
        ("  9:30  ", "09:30"),
    ] {
        assert_eq!(t(typed).as_deref(), Some(want), "{typed}");
    }
}

#[test]
fn am_and_pm_are_read_with_or_without_a_space_and_in_any_case() {
    for (typed, want) in [
        ("9pm", "21:00"),
        ("9 pm", "21:00"),
        ("9PM", "21:00"),
        ("9:30 pm", "21:30"),
        ("9:30pm", "21:30"),
        ("930pm", "21:30"),
        ("9am", "09:00"),
        ("9:30 AM", "09:30"),
        ("12am", "00:00"),
        ("12:15 am", "00:15"),
        ("12pm", "12:00"),
        ("12:30 pm", "12:30"),
        ("11:59 p.m.", "23:59"),
        ("1 a.m.", "01:00"),
    ] {
        assert_eq!(t(typed).as_deref(), Some(want), "{typed}");
    }
}

#[test]
fn text_that_is_not_a_time_is_refused() {
    for bad in [
        "", " ", "25:00", "24:00", "9:60", "930x", "93", "9:3", "12345", "13pm", "0pm", "0am",
        "9:30:", ":30", "abc", "9pm 9", "pm", "9::30", "-9", "9:30 xm", "1e3",
    ] {
        assert_eq!(parse_clock(bad), None, "{bad:?}");
    }
}

#[test]
fn what_is_written_is_read_back() {
    for h in 0..24 {
        for mi in [0, 5, 30, 59] {
            let time = Time { h, mi };
            assert_eq!(parse_clock(&time.iso()), Some(time));
        }
    }
}

#[test]
fn a_half_typed_time_is_not_a_time_until_it_is_one() {
    // While a person types 1445, "1" and "14" are times, "144" is 1:44, "1445" is 14:45; nothing in between is mistaken for another time.
    assert_eq!(t("1").as_deref(), Some("01:00"));
    assert_eq!(t("14").as_deref(), Some("14:00"));
    assert_eq!(t("144").as_deref(), Some("01:44"));
    assert_eq!(t("1445").as_deref(), Some("14:45"));
    assert_eq!(parse_clock("14:"), None);
    assert_eq!(parse_clock("14:4"), None);
}
