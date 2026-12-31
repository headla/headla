//! `size(text or list)`: how many characters or members, as a number like every other number of a formula (the language's own
//! `size` answers a whole number that cannot be added to a double, so `size(name) + 1` would fail).

use super::{ExprFunction, Moment};
use crate::items::expr::args::{exactly, kind};
use serde_json::Value;

crate::registry_entry! {
    /// The `size` function.
    Size: "size", order 90
}

impl ExprFunction for Size {
    fn signature(&self) -> &'static str {
        "size(text or list)"
    }

    fn about(&self) -> &'static str {
        "The number of characters of a text, or of members of a list."
    }

    fn call(&self, args: &[Value], _at: Moment) -> Result<Value, String> {
        let n = match &exactly("size", args, 1)?[0] {
            Value::String(s) => s.chars().count(),
            Value::Array(list) => list.len(),
            other => return Err(format!("size needs text or a list; got {}.", kind(other))),
        };
        Ok(Value::from(n as u64))
    }
}
