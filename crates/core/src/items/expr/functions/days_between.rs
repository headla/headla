//! `days_between(end, start)`: whole days from one date to another.

use crate::items::expr::args::{exactly, number, seconds_of};
use super::{ExprFunction, Moment};
use serde_json::Value;

crate::registry_entry! {
    /// The `days_between` function.
    DaysBetween: "days_between", order 110
}

impl ExprFunction for DaysBetween {
    fn signature(&self) -> &'static str {
        "days_between(end, start)"
    }

    fn about(&self) -> &'static str {
        "The whole days from the start date to the end date (negative when the end is first)."
    }

    fn call(&self, args: &[Value], _at: Moment) -> Result<Value, String> {
        let [end, start] = exactly("days_between", args, 2)? else {
            return Err("days_between takes an end and a start.".into());
        };
        let secs = seconds_of("days_between", end)? - seconds_of("days_between", start)?;
        number((secs / 86_400) as f64)
    }
}
