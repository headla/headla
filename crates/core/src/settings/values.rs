//! What the settings models share when they read, show and check their values (issue #531): the visible values of a
//! section, a whole number of a request body, the names a change touches and the range check of a number.

use crate::error::FieldError;
use serde_json::{Map, Value};

/// Add to `out` each of `all` whose key is in `visible`, in the order of `all`.
pub fn add_visible<const N: usize>(
    visible: &[&str],
    all: [(&str, Value); N],
    out: &mut Map<String, Value>,
) {
    for (key, value) in all {
        if visible.contains(&key) {
            out.insert(key.into(), value);
        }
    }
}

/// Add to `out` each key of `visible` that `all` (an object) holds, in the order of `visible`.
pub fn add_in_visible_order(visible: &[&str], all: &Value, out: &mut Map<String, Value>) {
    for f in visible {
        if let Some(v) = all.get(*f) {
            out.insert((*f).to_string(), v.clone());
        }
    }
}

/// A setting of a request body that must be a whole number (that fits in 32 bits).
pub fn whole_number(v: &Value) -> Result<u32, &'static str> {
    v.as_u64()
        .and_then(|n| u32::try_from(n).ok())
        .ok_or("Must be a whole number.")
}

/// A setting of a request body that must be true or false.
pub fn switch(v: &Value) -> Result<(), String> {
    if v.is_boolean() {
        Ok(())
    } else {
        Err("Must be true or false.".into())
    }
}

/// The names of `fields` whose place in `touched` is true, in order.
pub fn touched(fields: &[&'static str], touched: &[bool]) -> Vec<&'static str> {
    fields
        .iter()
        .zip(touched)
        .filter(|(_, t)| **t)
        .map(|(f, _)| *f)
        .collect()
}

/// Put `value` (when there is one) into `slot` if it is inside `range`; otherwise remember what is wrong with `field` in
/// `errors` and leave `slot` as it is.
pub fn take_in_range(
    field: &str,
    value: Option<u32>,
    range: &std::ops::RangeInclusive<u32>,
    slot: &mut u32,
    errors: &mut Vec<FieldError>,
) {
    let Some(n) = value else { return };
    if range.contains(&n) {
        *slot = n;
    } else {
        let message = format!("Must be between {} and {}.", range.start(), range.end());
        errors.push(FieldError::new(field, &message));
    }
}
