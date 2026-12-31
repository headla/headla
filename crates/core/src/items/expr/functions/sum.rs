//! `sum(a, b, ...)`: the total of some numbers.

use crate::items::expr::args::{number, numbers};
use super::{ExprFunction, Moment};
use serde_json::Value;

crate::registry_entry! {
    /// The `sum` function.
    Sum: "sum", order 40
}

impl ExprFunction for Sum {
    fn signature(&self) -> &'static str {
        "sum(a, b, ...)"
    }

    fn about(&self) -> &'static str {
        "The total of the numbers (0 for none)."
    }

    fn call(&self, args: &[Value], _at: Moment) -> Result<Value, String> {
        number(numbers("sum", args)?.into_iter().sum())
    }
}
