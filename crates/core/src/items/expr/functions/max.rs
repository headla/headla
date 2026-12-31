//! `max(a, b, ...)`: the largest of some numbers.

use crate::items::expr::args::{number, numbers, some};
use super::{ExprFunction, Moment};
use serde_json::Value;

crate::registry_entry! {
    /// The `max` function.
    Max: "max", order 30
}

impl ExprFunction for Max {
    fn signature(&self) -> &'static str {
        "max(a, b, ...)"
    }

    fn about(&self) -> &'static str {
        "The largest of the numbers."
    }

    fn call(&self, args: &[Value], _at: Moment) -> Result<Value, String> {
        let all = numbers("max", some("max", args)?)?;
        number(all.into_iter().fold(f64::NEG_INFINITY, f64::max))
    }
}
