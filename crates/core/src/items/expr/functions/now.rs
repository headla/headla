//! `now()`: the moment of the evaluation.

use crate::items::expr::args::exactly;
use super::{ExprFunction, Moment};
use crate::time::stamp::iso_of;
use serde_json::Value;

crate::registry_entry! {
    /// The `now` function.
    Now: "now", order 90
}

impl ExprFunction for Now {
    fn signature(&self) -> &'static str {
        "now()"
    }

    fn about(&self) -> &'static str {
        "The date and time of the moment the formula is worked out, in UTC."
    }

    fn asks_for_the_time(&self) -> bool {
        true
    }

    fn call(&self, args: &[Value], at: Moment) -> Result<Value, String> {
        exactly("now", args, 0)?;
        Ok(Value::String(iso_of(at.now)))
    }
}
