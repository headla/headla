//! `hours_between(end, start)`: whole hours from one time to another.

use crate::items::expr::args::{exactly, number};
use crate::items::expr::args::seconds_of;
use super::{ExprFunction, Moment};
use serde_json::Value;

crate::registry_entry! {
    /// The `hours_between` function.
    HoursBetween: "hours_between", order 120
}

impl ExprFunction for HoursBetween {
    fn signature(&self) -> &'static str {
        "hours_between(end, start)"
    }

    fn about(&self) -> &'static str {
        "The whole hours from the start time to the end time (negative when the end is first)."
    }

    fn call(&self, args: &[Value], _at: Moment) -> Result<Value, String> {
        let [end, start] = exactly("hours_between", args, 2)? else {
            return Err("hours_between takes an end and a start.".into());
        };
        let secs = seconds_of("hours_between", end)? - seconds_of("hours_between", start)?;
        number((secs / 3_600) as f64)
    }
}
