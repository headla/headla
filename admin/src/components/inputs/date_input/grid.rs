//! The arithmetic of the calendar grid: which days a month view shows and where each key of the
//! WAI-ARIA Authoring Practices "Date Picker Dialog" moves the focused day. Pure code,
//! unit-tested.

use crate::i18n::t;
use headla_core::time::{days_in_month, Date};

/// Rows of the grid; six weeks always cover a month.
pub const WEEKS: usize = 6;

/// The weeks of the month `focus` is in, starting on `week_start` (0 for Sunday): six rows of
/// seven days, with the end of the month before and the start of the one after.
pub fn weeks(focus: Date, week_start: u32) -> Vec<Vec<Date>> {
    let first = Date {
        y: focus.y,
        m: focus.m,
        d: 1,
    };
    let back = (first.weekday() + 7 - week_start % 7) % 7;
    let start = first.add_days(-i64::from(back));
    (0..WEEKS)
        .map(|w| (0..7).map(|d| start.add_days((w * 7 + d) as i64)).collect())
        .collect()
}

/// The day a key moves the focused day to: arrows by a day or a week, Home and End to the start and
/// end of the week, Page Up and Page Down by a month (a year with Shift), the same day number or
/// the last day of a shorter month.
pub fn key_target(focus: Date, key: &str, shift: bool, week_start: u32) -> Option<Date> {
    let into_week = (focus.weekday() + 7 - week_start % 7) % 7;
    Some(match key {
        "ArrowLeft" => focus.add_days(-1),
        "ArrowRight" => focus.add_days(1),
        "ArrowUp" => focus.add_days(-7),
        "ArrowDown" => focus.add_days(7),
        "Home" => focus.add_days(-i64::from(into_week)),
        "End" => focus.add_days(i64::from(6 - into_week)),
        "PageUp" if shift => focus.add_years(-1),
        "PageUp" => focus.add_months(-1),
        "PageDown" if shift => focus.add_years(1),
        "PageDown" => focus.add_months(1),
        _ => return None,
    })
}

/// Is `d` inside the optional limits?
pub fn allowed(d: Date, min: Option<Date>, max: Option<Date>) -> bool {
    min.is_none_or(|m| d >= m) && max.is_none_or(|m| d <= m)
}

/// The closest allowed day to `d`.
pub fn clamp_day(d: Date, min: Option<Date>, max: Option<Date>) -> Date {
    let d = min.map_or(d, |m| d.max(m));
    max.map_or(d, |m| d.min(m))
}

/// A quick range for a filter: its label and the first and last day, counted from `today`.
pub fn quick_ranges(today: Date) -> Vec<(String, Date, Date)> {
    let first_of_month = Date { d: 1, ..today };
    let last_of_month = Date {
        d: days_in_month(today.y, today.m),
        ..today
    };
    let last_month_end = first_of_month.add_days(-1);
    vec![
        (t!("components-date-input-today"), today, today),
        (
            t!("components-date-input-yesterday"),
            today.add_days(-1),
            today.add_days(-1),
        ),
        (
            t!("components-date-input-last-7-days"),
            today.add_days(-6),
            today,
        ),
        (
            t!("components-date-input-last-30-days"),
            today.add_days(-29),
            today,
        ),
        (
            t!("components-date-input-this-month"),
            first_of_month,
            last_of_month,
        ),
        (
            t!("components-date-input-last-month"),
            Date {
                d: 1,
                ..last_month_end
            },
            last_month_end,
        ),
    ]
}

#[cfg(test)]
#[path = "grid_tests.rs"]
mod tests;
