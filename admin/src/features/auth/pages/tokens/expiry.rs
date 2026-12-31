//! When a new token ends: a day in the form, one exact moment for the server (issue #1384). The person picks a day in the calendar, types
//! it, or takes a preset ("7 days"); what is sent is the last second of that day in the zone the admin writes times in, so the list
//! shows the day that was picked.

use crate::components::DateInput;
use crate::i18n::{t, zone};
use dioxus::prelude::*;
use headla_core::time::{day_end, iso_of, Date, Stamp};

/// The presets, in days from today.
const PRESETS: [i64; 4] = [1, 7, 30, 90];

/// The day a preset of `days` days picks: counted on the calendar, never as `days` times 24 hours, so a change of the clocks moves nothing.
fn preset(today: Date, days: i64) -> Date {
    today.add_days(days)
}

/// The moment the day of the form ends for a person whose clock is `clock`, in UTC; empty for an empty box (the token never ends). None
/// when the text of the box is not a day.
pub fn end_of(day: &str, clock: impl Fn(i64) -> Stamp) -> Option<String> {
    if day.trim().is_empty() {
        return Some(String::new());
    }
    Some(iso_of(day_end(Date::parse_iso(day)?, clock)))
}

/// The day box with its presets. A preset is pressed while the box holds its day; pressing it again empties the box.
#[component]
pub fn ExpiryField(value: String, onchange: EventHandler<String>) -> Element {
    let today = zone::today();
    let days = PRESETS.map(|n| (n, preset(today, n).iso()));
    rsx! {
        // The admin's date control, as the Activity filter has it: a grey hint and an outline calendar, not the browser's own box.
        div { class: "field",
            label { class: "label", r#for: "field-token-expires", {t!("auth-tokens-last-day")} }
            DateInput { id: "field-token-expires", value: value.clone(), testid: "token-expires", aria_label: t!("auth-tokens-last-day"),
                placeholder: t!("auth-tokens-no-end-date"), words: true, onchange }
            div { class: "date-quick date-presets", role: "group", "aria-label": t!("auth-tokens-ends-after"),
                for (n, day) in days {
                    button { key: "{n}", class: "btn btn-default", r#type: "button", "data-testid": "token-expires-in-{n}",
                        "aria-pressed": if day == value { "true" } else { "false" },
                        onclick: {
                            let next = if day == value { String::new() } else { day };
                            move |_| onchange.call(next.clone())
                        },
                        {t!("auth-tokens-days", count = n)}
                    }
                }
            }
            div { class: "description", {t!("auth-tokens-leave-empty-for-token-that")} }
        }
    }
}

#[cfg(test)]
mod tests {
    //! New: no test of the admin goes from a day to a moment. The closest, in `i18n/zone.rs`, pick a zone; outside a browser every zone
    //! reads as UTC, so the clock of Berlin is written here.
    use super::*;
    use headla_core::time::{epoch, stamp_of};

    /// The clock of Berlin in 2026: summer time from 29 March to 25 October, 01:00 UTC.
    fn berlin(secs: i64) -> Stamp {
        let summer = epoch("2026-03-29T01:00:00Z")..epoch("2026-10-25T01:00:00Z");
        let hours = if summer.contains(&Some(secs)) { 2 } else { 1 };
        stamp_of(secs + hours * 3_600)
    }

    #[test]
    fn a_day_is_sent_as_its_last_second_where_the_person_is() {
        let end = |day: &str| end_of(day, berlin).unwrap_or_default();
        assert_eq!(end("2026-03-28"), "2026-03-28T22:59:59+00:00", "winter");
        assert_eq!(end("2026-03-29"), "2026-03-29T21:59:59+00:00", "23 hours");
        assert_eq!(end("2026-10-24"), "2026-10-24T21:59:59+00:00", "summer");
        assert_eq!(end("2026-10-25"), "2026-10-25T22:59:59+00:00", "25 hours");
        let yangon = |secs: i64| stamp_of(secs + 23_400);
        let there = end_of("2026-10-25", yangon);
        assert_eq!(there.as_deref(), Some("2026-10-25T17:29:59+00:00"));
    }

    #[test]
    fn an_empty_box_never_ends_and_other_text_is_not_end_of() {
        assert_eq!(end_of("", berlin).as_deref(), Some(""));
        assert_eq!(end_of(" ", berlin).as_deref(), Some(""));
        assert_eq!(end_of("31/31/2026", berlin), None);
        assert_eq!(end_of("2026-02-30", berlin), None);
    }

    #[test]
    fn a_preset_counts_days_of_the_calendar_and_not_hours() {
        // 02:30 in Berlin on the day before the clocks go back: that day and the next have 49 hours.
        let now = berlin(epoch("2026-10-24T00:30:00Z").unwrap_or_default());
        assert_eq!((now.day, now.hour, now.minute), (24, 2, 30));
        let today = Date::new(now.year as i32, now.month, now.day).unwrap();
        let day = preset(today, 1).iso();
        assert_eq!(day, "2026-10-25");
        let end = end_of(&day, berlin);
        assert_eq!(end.as_deref(), Some("2026-10-25T22:59:59+00:00"));
        assert_eq!(preset(today, 90).iso(), "2027-01-22");
    }
}
