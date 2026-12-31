//! `coalesce(a, b, ...)`: the first value that is not empty.

use super::{ExprFunction, Moment};
use serde_json::Value;

crate::registry_entry! {
    /// The `coalesce` function.
    Coalesce: "coalesce", order 100
}

impl ExprFunction for Coalesce {
    fn signature(&self) -> &'static str {
        "coalesce(a, b, ...)"
    }

    fn about(&self) -> &'static str {
        "The first value that is not empty (empty when all are)."
    }

    fn call(&self, args: &[Value], _at: Moment) -> Result<Value, String> {
        Ok(args.iter().find(|v| !v.is_null()).cloned().unwrap_or(Value::Null))
    }
}
