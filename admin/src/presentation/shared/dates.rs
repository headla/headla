//! The three date controls (date, time, date and time) share one stored shape: the form keeps every date as
//! `YYYY-MM-DDTHH:MM`; the date control shows the day (and saves midnight), the time control shows the
//! time of day (and saves it on 1970-01-01), so one shape serves the three. Here are the conversions
//! and the three editors; each control module picks its own. Text that was typed and is not a day or a time stays in the form as
//! typed (the controls hand it back to their field so it is not lost), and `problem` says so when the form is saved.

use super::{ChangeZone, OwnZone};
use crate::components::{expected_date, expected_time, DateInput, DateTimeInput, TimeInput};
use crate::i18n::{isolate, t};
use crate::util::options::read;
use dioxus::prelude::*;
use headla_core::time::{Date, Time};
use serde_json::Value;

/// The day a form date starts with (`2026-01-31` and `2026-01-31T09:30`), if it does.
fn day_start(text: &str) -> Option<&str> {
    let day = text.get(..10)?;
    (Date::parse_iso(day).is_some() && (text.len() == 10 || text[10..].starts_with('T')))
        .then_some(day)
}

/// The day of a form date (`2026-01-31T09:30` gives `2026-01-31`); text that is not a date is given back as it is.
pub fn day_of(text: &str) -> String {
    day_start(text).unwrap_or(text).to_string()
}

/// The form date of a day: midnight; a day that is not one (text that was typed) stays as it is.
pub fn from_day(day: &str) -> String {
    if day.is_empty() || Date::parse_iso(day).is_none() {
        day.to_string()
    } else {
        format!("{day}T00:00")
    }
}

/// The time of day of a form date (`1970-01-01T09:30` gives `09:30`); text that is not a date is given back as it is.
pub fn time_of(text: &str) -> String {
    match text.split_once('T') {
        Some((day, time)) if Date::parse_iso(day).is_some() => time.chars().take(5).collect(),
        _ => text.to_string(),
    }
}

/// The form date of a time of day: on 1970-01-01; a time that is not one (text that was typed) stays as it is.
pub fn from_time(time: &str) -> String {
    if time.is_empty() || Time::parse(time).is_none() {
        time.to_string()
    } else {
        format!("1970-01-01T{time}")
    }
}

/// What is wrong with the form text of a day, a time of day or a day and time between the limits: None when it is fine.
pub fn problem(kind: &str, text: &str, min: &str, max: &str, label: &str) -> Option<String> {
    if text.trim().is_empty() {
        return None;
    }
    let (lo, hi) = (Date::parse_iso(&day_of(min)), Date::parse_iso(&day_of(max)));
    let within = |day: &str| {
        Date::parse_iso(day).is_some_and(|d| lo.is_none_or(|l| d >= l) && hi.is_none_or(|h| d <= h))
    };
    let (day, time) = (day_of(text), time_of(text));
    let clock = Time::parse(&time).is_some();
    let sound = match kind {
        "time" => {
            Time::parse(text).is_some()
                || (clock && day_start(text).is_some_and(|d| d == "1970-01-01"))
        }
        "day" => day_start(text).is_some() && within(&day),
        _ => day_start(text).is_some() && text.len() == 16 && clock && within(&day),
    };
    (!sound).then(|| {
        let expected = if kind == "time" {
            expected_time()
        } else {
            expected_date(&day_of(min), &day_of(max))
        };
        t!(
            "shared-typed-wrong",
            label = isolate(label),
            expected = expected
        )
    })
}

/// What the three date editors are given: the options of the control (its limits), the value of the form, what to call with a new
/// one, and the test id, whether it is read-only and the label the screen reader reads.
#[derive(Props, Clone, PartialEq)]
pub struct DateProps {
    pub options: Value,
    pub value: String,
    pub onchange: EventHandler<String>,
    pub testid: String,
    pub disabled: bool,
    pub label: String,
}

/// The earliest and the latest the options allow, as written there (empty when not set).
fn limits(o: &Range) -> (String, String) {
    (o.min.clone(), o.max.clone())
}

/// The options of the date, time and date-time controls: the earliest and the latest, and the minutes between the times offered.
#[derive(Default)]
pub struct Range {
    min: String,
    max: String,
    step: Option<f64>,
}

headla_wire::json_read!(Range {
    min: default,
    max: default,
    step
});

impl Range {
    /// The earliest and the latest the options of a field allow (empty when not set).
    pub fn of(options: &Value) -> (String, String) {
        limits(&read(options))
    }
}

/// A day, between the limits of the options.
#[component]
pub fn DayControl(props: DateProps) -> Element {
    let (min, max) = Range::of(&props.options);
    let (onchange, value) = (props.onchange, day_of(&props.value));
    rsx! {
        DateInput {
            value, aria_label: "{props.label}", testid: "{props.testid}", min: day_of(&min), max: day_of(&max), readonly: props.disabled, quick: true,
            onchange: move |d: String| onchange.call(from_day(&d)),
        }
    }
}

/// The minutes between the times the picker offers, from the options (0: the default).
fn step(o: &Range) -> u32 {
    o.step.map_or(0, |s| s as u32)
}

/// A time of day, between the limits of the options.
#[component]
pub fn ClockControl(props: DateProps) -> Element {
    let o: Range = read(&props.options);
    let ((min, max), onchange) = (limits(&o), props.onchange);
    rsx! {
        TimeInput { value: time_of(&props.value), aria_label: "{props.label}", testid: "{props.testid}", readonly: props.disabled, quick: true,
            min, max, step: step(&o), onchange: move |t: String| onchange.call(from_time(&t)) }
    }
}

/// A day and a time, between the limits of the options.
#[component]
pub fn StampControl(props: DateProps) -> Element {
    let o: Range = read(&props.options);
    let (min, max) = limits(&o);
    let (testid, value, for_action) = (
        props.testid.clone(),
        props.value.clone(),
        props.testid.clone(),
    );
    // A note under the boxes names the zone they are typed in and the person's own, with the moment in words; Change time zone stands
    // in the row of Now and Clear (issue #109).
    rsx! {
        DateTimeInput { value: props.value, aria_label: "{props.label}", zone: "UTC", testid: "{props.testid}", min, max, step: step(&o),
            readonly: props.disabled, quick: true, onchange: props.onchange, zone_note: Some(rsx! { OwnZone { testid, value } }),
            zone_action: Some(rsx! { ChangeZone { testid: for_action } }), zone_beside: true }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_three_date_controls_share_one_form_shape() {
        assert_eq!(day_of("2026-01-31T09:30"), "2026-01-31");
        assert_eq!(from_day("2026-01-31"), "2026-01-31T00:00");
        assert_eq!(time_of("1970-01-01T09:30"), "09:30");
        assert_eq!(from_time("09:30"), "1970-01-01T09:30");
        assert_eq!(
            (from_day(""), from_time(""), day_of(""), time_of("")),
            (String::new(), String::new(), String::new(), String::new())
        );
        assert_eq!(day_of(&from_day("2026-02-01")), "2026-02-01");
        assert_eq!(time_of(&from_time("18:05")), "18:05");
    }

    #[test]
    fn text_that_was_typed_stays_as_typed_in_the_form() {
        for wrong in ["28/11/2026", "Today", "9x", "2026-11-2"] {
            assert_eq!(day_of(wrong), wrong);
            assert_eq!(from_day(wrong), wrong);
            assert_eq!(time_of(wrong), wrong);
            assert_eq!(from_time(wrong), wrong);
        }
    }

    #[test]
    fn the_form_says_what_is_wrong_with_a_day_a_time_and_a_day_and_time() {
        let fine = |kind: &str, text: &str, min: &str, max: &str| {
            problem(kind, text, min, max, "When").is_none()
        };
        assert!(fine("day", "", "", ""));
        assert!(fine("day", "2026-11-28", "", "") && fine("day", "2026-11-28T00:00", "", ""));
        assert!(
            fine("time", "09:30", "", "")
                && fine("time", "09:30:00", "", "")
                && fine("time", "1970-01-01T09:30", "", "")
        );
        assert!(fine("stamp", "2026-11-28T09:30", "", ""));
        assert!(fine("day", "2026-11-28", "2026-11-01", "2026-11-30"));
        for (kind, text) in [
            ("day", "28/11/2026"),
            ("day", "Today"),
            ("time", "9x"),
            ("time", "25:00"),
            ("stamp", "2026-11-28T9"),
            ("stamp", "2026-11-28\u{1f}9x"),
            ("stamp", "x\u{1f}09:30"),
        ] {
            let said = problem(kind, text, "", "", "When").unwrap_or_default();
            assert!(said.starts_with("When"), "{text}: {said}");
        }
        assert!(!fine("day", "2026-12-01", "2026-11-01", "2026-11-30"));
        assert!(!fine("stamp", "2026-10-31T09:30", "2026-11-01", ""));
    }
}
