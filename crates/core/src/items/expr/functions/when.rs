//! `if(condition, then, otherwise)`: one of two values, by a yes or no.

use crate::items::expr::args::{exactly, kind};
use super::{ExprFunction, Moment};
use serde_json::Value;

crate::registry_entry! {
    /// The `if` function.
    When: "if", order 50
}

impl ExprFunction for When {
    fn signature(&self) -> &'static str {
        "if(condition, then, otherwise)"
    }

    fn about(&self) -> &'static str {
        "The second value when the condition is true, the third when it is false."
    }

    fn call(&self, args: &[Value], _at: Moment) -> Result<Value, String> {
        let [cond, then, otherwise] = exactly("if", args, 3)? else {
            return Err("if takes a condition and two values.".into());
        };
        match cond {
            Value::Bool(true) => Ok(then.clone()),
            Value::Bool(false) => Ok(otherwise.clone()),
            other => Err(format!("The condition of if must be true or false; got {}.", kind(other))),
        }
    }
}
