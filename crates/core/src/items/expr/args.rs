//! Reading the arguments of a call: the checks every function repeats, with the sentence a refusal says.

use crate::items::told;
use crate::time::{civil::Date, stamp};
use serde_json::{Number, Value};

/// A number as JSON: a whole number when it is one, so `2 + 3` is written `5`, not `5.0`.
pub fn number(n: f64) -> Result<Value, String> {
    if !n.is_finite() {
        return Err("The result is not a finite number.".into());
    }
    let whole = n.fract() == 0.0 && n.abs() < 9.0e15;
    // The cast is exact: `n` is whole and below 2^53.
    let made = if whole {
        Some(Number::from(n as i64))
    } else {
        Number::from_f64(n)
    };
    made.map(Value::Number)
        .ok_or_else(|| "The result is not a number.".to_string())
}

/// Exactly `n` arguments.
pub fn exactly<'a>(name: &str, args: &'a [Value], n: usize) -> Result<&'a [Value], String> {
    if args.len() == n {
        return Ok(args);
    }
    let s = if n == 1 { "" } else { "s" };
    Err(format!("{name} takes {n} value{s}, not {}.", args.len()))
}

/// At least one argument.
pub fn some<'a>(name: &str, args: &'a [Value]) -> Result<&'a [Value], String> {
    if args.is_empty() {
        return Err(format!("{name} needs at least one value."));
    }
    Ok(args)
}

/// The argument as a number.
pub fn as_number(name: &str, v: &Value) -> Result<f64, String> {
    v.as_f64()
        .ok_or_else(|| format!("{name} needs numbers; got {}.", kind(v)))
}

/// The argument as text.
pub fn as_text<'a>(name: &str, v: &'a Value) -> Result<&'a str, String> {
    v.as_str()
        .ok_or_else(|| format!("{name} needs text; got {}.", kind(v)))
}

/// Every argument as a number; one list argument counts as its members.
pub fn numbers(name: &str, args: &[Value]) -> Result<Vec<f64>, String> {
    let flat: Vec<&Value> = match args {
        [Value::Array(list)] => list.iter().collect(),
        _ => args.iter().collect(),
    };
    flat.into_iter().map(|v| as_number(name, v)).collect()
}

/// What a value is, in a word for a person.
pub fn kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "an empty value",
        Value::Bool(_) => "a yes or no",
        Value::Number(_) => "a number",
        Value::String(_) => "text",
        Value::Array(_) => "a list",
        Value::Object(_) => "an object",
    }
}

/// Seconds since 1970 of a date (`2026-11-26`) or a UTC timestamp, read from text.
pub fn seconds_of(name: &str, v: &Value) -> Result<i64, String> {
    let s = as_text(name, v)?;
    Date::parse_iso(s)
        .map(|d| d.to_days() * 86_400)
        .or_else(|| stamp::epoch(s))
        .ok_or_else(|| format!("{name} needs dates or times like 2026-11-26 or 2026-11-26T09:30:00+00:00; got \"{s}\".", s = told(s)))
}
