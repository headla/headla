//! `concat(a, b, ...)`: values joined into one text.

use super::{ExprFunction, Moment};
use crate::items::expr::text_limit;
use serde_json::Value;
use std::borrow::Cow;

crate::registry_entry! {
    /// The `concat` function.
    Concat: "concat", order 60
}

impl ExprFunction for Concat {
    fn signature(&self) -> &'static str {
        "concat(a, b, ...)"
    }

    fn about(&self) -> &'static str {
        "The values written one after another as text; an empty value adds nothing."
    }

    fn call(&self, args: &[Value], _at: Moment) -> Result<Value, String> {
        let mut parts: Vec<Cow<str>> = vec![];
        for v in args {
            match v {
                Value::Null => {}
                Value::String(s) => parts.push(s.into()),
                Value::Number(_) | Value::Bool(_) => parts.push(v.to_string().into()),
                _ => return Err("concat joins text, numbers and yes-or-no values.".into()),
            }
        }
        // The lengths first: a text over the limit is never built.
        text_limit::step(parts.iter().map(|p| p.len()))?;
        Ok(Value::String(parts.concat()))
    }
}
