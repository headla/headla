//! `min(a, b, ...)`: the smallest of some numbers.

use crate::items::expr::args::{number, numbers, some};
use super::{ExprFunction, Moment};
use serde_json::Value;

crate::registry_entry! {
    /// The `min` function.
    Min: "min", order 20
}

impl ExprFunction for Min {
    fn signature(&self) -> &'static str {
        "min(a, b, ...)"
    }

    fn about(&self) -> &'static str {
        "The smallest of the numbers."
    }

    fn call(&self, args: &[Value], _at: Moment) -> Result<Value, String> {
        let all = numbers("min", some("min", args)?)?;
        number(all.into_iter().fold(f64::INFINITY, f64::min))
    }
}
