//! The checks of a value written to a field that more than one control makes: lists of words, how
//! many, a number on a scale, the longest text. Each control calls what it needs.

use crate::items::decimal::Decimal;
use crate::items::told_each;
use serde_json::{json, Value};

fn bad(what: &str) -> String {
    what.to_string()
}

/// The words of a list value, or what is wrong with it.
pub fn words(v: &Value, what: &str) -> Result<Vec<String>, String> {
    let list = v
        .as_array()
        .ok_or_else(|| bad(&format!("must be a list of {what}")))?;
    list.iter()
        .map(|w| match w.as_str() {
            Some(s) if !s.trim().is_empty() => Ok(s.trim().to_string()),
            _ => Err(bad(&format!("must be a list of {what}"))),
        })
        .collect()
}

/// The list holds at least `min` and at most the option `max_key` of `opts`.
pub fn count(list: &[String], opts: &Value, max_key: &str) -> Result<(), String> {
    let min = opts.get("min").and_then(Value::as_u64).unwrap_or(0) as usize;
    let max = opts
        .get(max_key)
        .and_then(Value::as_u64)
        .map_or(usize::MAX, |n| n as usize);
    if list.len() < min {
        return Err(bad(&format!("needs at least {min}")));
    }
    if list.len() > max {
        return Err(bad(&format!("takes at most {max}")));
    }
    Ok(())
}

/// Several choices: each is one of `choices`, none twice, as many as the options allow.
pub fn several(choices: &[String], v: &Value, opts: &Value) -> Result<Value, String> {
    let mut out: Vec<String> = vec![];
    for w in words(v, "choices")? {
        if !choices.contains(&w) {
            return Err(bad(&format!(
                "must be choices from: {}",
                told_each(choices)
            )));
        }
        if !out.contains(&w) {
            out.push(w);
        }
    }
    count(&out, opts, "max")?;
    Ok(json!(out))
}

/// A number between the options `min` and `max`.
pub fn number(v: &Value, opts: &Value) -> Result<(), String> {
    // Compared as exact decimals: a value of a decimal field is text, and 19.99 is not a binary float.
    let Some(n) = Decimal::of_value(v) else {
        return Ok(());
    };
    if let Some(lo) = Decimal::of_value(&opts["min"]).filter(|lo| n < *lo) {
        return Err(bad(&format!("must be at least {}", lo.text())));
    }
    if let Some(hi) = Decimal::of_value(&opts["max"]).filter(|hi| n > *hi) {
        return Err(bad(&format!("must be at most {}", hi.text())));
    }
    Ok(())
}

/// A text of at most the option `max_length` characters.
pub fn length(v: &Value, opts: &Value) -> Result<(), String> {
    let n = v.as_str().map_or(0, |s| s.chars().count());
    match opts["max_length"].as_u64() {
        Some(max) if n as u64 > max => Err(bad(&format!("is at most {max} characters"))),
        _ => Ok(()),
    }
}
