//! Field validation: check and convert one incoming value for a field before
//! it reaches PostgreSQL.

use super::decimal::{Decimal, MAX_DIGITS};
use super::{told, told_each};
use crate::error::{reason, ApiError, ApiResult};
use crate::model::Field;
use crate::presentation::check_value;
use crate::time::is_date;
use serde_json::{json, Value};

pub(crate) fn invalid(coll: &str, f: &Field, what: &str) -> ApiError {
    ApiError::field(f.field.as_str(), says(coll, f, what))
}

/// A value is needed and there is none.
fn required(coll: &str, f: &Field, what: &str) -> ApiError {
    ApiError::field_because(f.field.as_str(), says(coll, f, what), reason::REQUIRED)
}

fn says(coll: &str, f: &Field, what: &str) -> String {
    format!(
        "Value for field \"{}\" in collection \"{}\" {}.",
        told(&f.field),
        told(coll),
        what
    )
}

/// Text: a string (a number or a boolean is written as its text unless the field is a UUID), not empty when
/// the field is required, and a UUID when `uuid`.
pub(crate) fn text(coll: &str, f: &Field, v: Value, uuid: bool) -> ApiResult<Value> {
    match v {
        Value::String(s) => {
            if f.required && s.trim().is_empty() {
                return Err(required(coll, f, "can't be empty"));
            }
            if uuid && uuid::Uuid::parse_str(&s).is_err() {
                return Err(invalid(coll, f, "must be a UUID"));
            }
            Ok(Value::String(s))
        }
        Value::Number(n) if !uuid => Ok(Value::String(n.to_string())),
        Value::Bool(b) if !uuid => Ok(Value::String(b.to_string())),
        _ => Err(invalid(coll, f, "must be text")),
    }
}

/// The size from which a whole number that was sent with a point or an exponent is refused: 2^53. JSON reads such a number as the nearest
/// binary one (`float_roundtrip` of `serde_json`, issue #2055), and from here on that can be another whole number: 2^53 + 1 is read as 2^53.
const INEXACT: f64 = 9_007_199_254_740_992.0;

/// A whole number written as a number (with a point or an exponent too, when it is smaller than [`INEXACT`]) or as text; anything else is
/// none, and so is a number outside the range of `i64` (issue #2015).
pub fn whole_number(v: &Value) -> Option<i64> {
    match v {
        Value::Number(n) => n.as_i64().or_else(|| {
            let x = n.as_f64()?;
            (x.fract() == 0.0 && x.abs() < INEXACT).then_some(x as i64)
        }),
        Value::String(s) => s.trim().parse::<i64>().ok(),
        _ => None,
    }
}

fn boolean(v: &Value) -> Option<bool> {
    match v {
        Value::Bool(b) => Some(*b),
        Value::Number(n) if n.as_i64() == Some(1) => Some(true),
        Value::Number(n) if n.as_i64() == Some(0) => Some(false),
        Value::String(s) if s == "true" || s == "1" => Some(true),
        Value::String(s) if s == "false" || s == "0" => Some(false),
        _ => None,
    }
}

/// A whole number (a text of digits is read).
pub(crate) fn coerce_whole_number(coll: &str, f: &Field, v: &Value) -> ApiResult<Value> {
    Ok(json!(whole_number(v).ok_or_else(|| invalid(
        coll,
        f,
        "must be a whole number"
    ))?))
}

/// A link to an item of a related collection: a key of that collection's kind, as the kind writes a link (`KeyKindSpec::link_value`:
/// a whole number, a UUID or a text key).
pub(crate) fn coerce_key(coll: &str, f: &Field, v: &Value) -> ApiResult<Value> {
    let kind = f.related_key.unwrap_or_default();
    kind.spec()
        .link_value(v)
        .ok_or_else(|| invalid(coll, f, &format!("must be {}", kind.described())))
}

/// An exact decimal (issue #253): a number or a text of digits, answered as the text it is written as (`19.99`, `1234.50`), never
/// through a binary float.
pub(crate) fn coerce_decimal(coll: &str, f: &Field, v: &Value) -> ApiResult<Value> {
    Decimal::of_value(v)
        .map(|d| Value::String(d.text()))
        .ok_or_else(|| {
            invalid(
                coll,
                f,
                &format!("must be a decimal number with at most {MAX_DIGITS} digits"),
            )
        })
}

/// `true` or `false` (also 1, 0 and their texts).
pub(crate) fn coerce_boolean(coll: &str, f: &Field, v: &Value) -> ApiResult<Value> {
    Ok(json!(boolean(v).ok_or_else(|| invalid(
        coll,
        f,
        "must be true or false"
    ))?))
}

/// A day or a moment, read to its end, so PostgreSQL takes what is stored (issue #1411).
pub(crate) fn coerce_date(coll: &str, f: &Field, v: Value) -> ApiResult<Value> {
    match &v {
        Value::String(s) if is_date(s) => Ok(v),
        _ => Err(invalid(
            coll,
            f,
            "must be a date like 2026-01-31 or 2026-01-31T09:30:00Z",
        )),
    }
}

fn check_choice(coll: &str, f: &Field, out: &Value) -> ApiResult<()> {
    match out {
        Value::String(s) if !f.choices.is_empty() && !f.choices.iter().any(|c| c == s) => {
            Err(invalid(
                coll,
                f,
                &format!("must be one of: {}", told_each(&f.choices)),
            ))
        }
        _ => Ok(()),
    }
}

/// Check and convert one incoming value for a field.
pub fn coerce(coll: &str, f: &Field, v: Value) -> ApiResult<Value> {
    if v.is_null() {
        if f.required {
            return Err(required(coll, f, "can't be null"));
        }
        return Ok(Value::Null);
    }
    let out = f.field_type.spec().coerce(coll, f, v)?;
    check_choice(coll, f, &out)?;
    check_value(f, out).map_err(|what| invalid(coll, f, &what))
}

/// A field's default value must itself be a valid value (required is not checked).
pub fn check_default(coll: &str, f: &Field) -> ApiResult<()> {
    if !f.default_value.is_null() {
        let optional = Field {
            required: false,
            ..f.clone()
        };
        coerce(coll, &optional, f.default_value.clone())?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "value_tests.rs"]
mod tests;
