//! Date, date and time, time and date range inputs: typed entry in the locale's order plus a
//! calendar popover (WAI-ARIA Authoring Practices "Date Picker Dialog" example). Values go in and
//! out as ISO 8601.

mod calendar;
mod clean;
mod clock;
mod datetime;
mod grid;
mod input;
pub mod locale;
mod picker;
mod quick;
mod range;
mod range_exit;
mod time;
mod words;

pub use datetime::DateTimeInput;
pub use input::{expected_date, DateInput};
pub use locale::browser_locale;
pub use range::DateRangeInput;
pub use time::{expected_time, TimeInput};
