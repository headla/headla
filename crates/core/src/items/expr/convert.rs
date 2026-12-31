//! JSON values to and from the values of the expression engine. Every number is a double, so `2 * 1.5` and `price * 2` work
//! and `7 / 2` is `3.5`; a whole result is written back as a whole number.

use cel::Value as Cel;
use serde_json::Value;
use std::sync::Arc;

/// A JSON value as the engine reads it. An object has no meaning in a formula and reads as empty.
pub(super) fn to_cel(v: &Value) -> Cel {
    match v {
        Value::Bool(b) => Cel::Bool(*b),
        Value::Number(n) => n.as_f64().map_or(Cel::Null, Cel::Float),
        Value::String(s) => Cel::String(Arc::new(s.clone())),
        Value::Array(list) => Cel::List(Arc::new(list.iter().map(to_cel).collect())),
        Value::Null | Value::Object(_) => Cel::Null,
    }
}

/// A value of the engine as JSON, or why it cannot be one.
pub(super) fn from_cel(v: &Cel) -> Result<Value, String> {
    Ok(match v {
        Cel::Null => Value::Null,
        Cel::Bool(b) => Value::Bool(*b),
        Cel::Int(n) => Value::from(*n),
        Cel::UInt(n) => Value::from(*n),
        Cel::Float(f) => crate::items::expr::args::number(*f)?,
        Cel::String(s) => Value::String(s.to_string()),
        Cel::List(list) => Value::Array(list.iter().map(from_cel).collect::<Result<_, _>>()?),
        _ => return Err("The result must be a number, text, a yes or no, or empty.".into()),
    })
}
