//! What the server does with a payload before it is written: the calculated fields are worked out whatever the client sent, the
//! `set` rules apply, and the rules that refuse (`required`, `readonly`, `valid`) are enforced. The admin can be bypassed, so
//! this is the authority; the admin only previews it with the same `evaluate`.

use super::evaluate::{evaluate, Form};
use crate::error::{ApiError, ApiResult, FieldError};
use crate::items::decimal::Decimal;
use crate::items::{told, Item};
use crate::model::types::FilterClass;
use crate::model::{Collection, Field};
use serde_json::{Map, Value};

/// What a client is told when a formula or rule fails at run time: a fixed sentence, never the engine's text.
pub(super) const CANNOT_WORK_OUT: &str =
    "This field's formula or rule cannot be worked out for this item.";

fn is_empty(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s.trim().is_empty(),
        _ => false,
    }
}

/// The title of `field` as a refusal repeats it.
fn title(c: &Collection, field: &str) -> String {
    c.field(field).map(|f| told(&f.title())).unwrap_or_default()
}

/// The fields that are not valid: formulas and conditions that failed, a required value that is empty, a locked value that
/// changed (judged on the stored item; a lock protects a value that exists: a new item has nothing to protect), and the `valid` rules that do not hold.
/// The stored item never holds the links of a field without a column, so a locked one is refused unless `kept` names it.
fn refusals(
    c: &Collection,
    (stored, kept): (Option<&Item>, &[String]),
    sent: &Map<String, Value>,
    form: &Form,
    now: i64,
) -> Vec<FieldError> {
    let mut bad: Vec<FieldError> = vec![];
    for (field, e) in &form.problems {
        // The engine's text can print operand values, even of a field the caller may not read: it stays in the server log, as one short line (`log::safe`).
        tracing::debug!(collection = %c.collection, field = %field, detail = %crate::log::safe(&e.to_string()), "formula or rule failed");
        tracing::warn!(collection = %c.collection, field = %field, "formula or rule cannot be worked out");
        bad.push(FieldError::new(field.clone(), CANNOT_WORK_OUT));
    }
    for field in form
        .required
        .iter()
        .filter(|f| is_empty(form.values.get(*f)))
    {
        let said = format!("{} is required here.", title(c, field));
        bad.push(FieldError::new(field.clone(), said));
    }
    // A lock is judged on the item as stored: a payload cannot lift a lock and change the value in one request.
    let locks = stored
        .map(|s| evaluate(c, s, now).readonly)
        .unwrap_or_default();
    for field in locks.iter().filter(|f| match c.field(f) {
        Some(x) if !x.has_column() => sent.contains_key(*f) && !kept.contains(f),
        x => {
            let same = is_number(x).then_some(same_digits as Same);
            changed(stored.and_then(|s| s.get(*f)), sent.get(*f), same)
        }
    }) {
        let said = format!(
            "{} is locked and cannot be changed right now.",
            title(c, field)
        );
        bad.push(FieldError::new(field.clone(), said));
    }
    bad.extend(
        form.invalid
            .iter()
            .map(|(f, m)| FieldError::new(f.clone(), m.clone())),
    );
    bad
}

/// A number as the API reads it: a number, or a decimal written as text (`"10"`), so `10` and `"10"` are the same value.
fn number_of(v: &Value) -> Option<f64> {
    match v {
        Value::Number(n) => n.as_f64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

fn is_number(f: Option<&Field>) -> bool {
    f.is_some_and(|f| f.field_type.filter_class() == FilterClass::Number)
}

/// Are two values the same number? None when one of them is no number.
type Same = fn(&Value, &Value) -> Option<bool>;

/// The same binary number, which holds about 16 digits: how the result of a formula is compared, because a formula works with them.
fn same_binary(a: &Value, b: &Value) -> Option<bool> {
    Some(number_of(a)? == number_of(b)?)
}

/// The same number in every digit, however many there are (`"10"` and `10.0` are the same): how a lock compares (issues #1881 and #1910).
/// None for a value that is no plain number (a text with an exponent, `"NaN"`): it is the same only when it is the same text.
fn same_digits(a: &Value, b: &Value) -> Option<bool> {
    Some(Decimal::of_value_to_compare(a)? == Decimal::of_value_to_compare(b)?)
}

/// Does the payload give the field a value other than the stored one (an empty value is the same as none)? `same` compares the values of a
/// number field; those of any other field have none, because `"1"` and `"1.0"` are two different texts.
fn changed(before: Option<&Value>, sent: Option<&Value>, same: Option<Same>) -> bool {
    let Some(v) = sent else { return false };
    if v.is_null() && before.is_none_or(Value::is_null) {
        return false;
    }
    let same_number = same.zip(before).and_then(|(same, b)| same(b, v));
    !same_number.unwrap_or(Some(v) == before)
}

/// The payload to write for an item: `stored` is the item as it is now (None for a new item), `payload` what the client sent.
/// The answer is the payload without the values of calculated fields, plus the values that formulas and `set` rules give where
/// they differ from what is stored; or the refusal, one entry for each field that is not valid. Any links in the payload count as a change
/// of a locked field; a caller that knows the links there are uses [`on_write_with_links`].
pub fn on_write(
    c: &Collection,
    stored: Option<&Item>,
    payload: &Map<String, Value>,
    now: i64,
) -> ApiResult<Map<String, Value>> {
    on_write_with_links(c, (stored, &[]), payload, now)
}

/// [`on_write`] for a caller that compared the links in the payload with those there are: `kept` names the fields without a column whose
/// links the payload leaves as they are, which a lock lets pass.
pub fn on_write_with_links(
    c: &Collection,
    (stored, kept): (Option<&Item>, &[String]),
    payload: &Map<String, Value>,
    now: i64,
) -> ApiResult<Map<String, Value>> {
    let calculated = c.fields.iter().filter(|f| f.is_calculated());
    let calculated: Vec<&str> = calculated.map(|f| f.field.as_str()).collect();
    if calculated.is_empty() && c.fields.iter().all(|f| f.rules.is_empty()) {
        return Ok(payload.clone());
    }
    let mut sent = payload.clone();
    sent.retain(|k, _| !calculated.contains(&k.as_str()));
    let mut given: Map<String, Value> = match stored {
        Some(item) => item.clone(),
        None => c
            .fields
            .iter()
            .filter(|f| !f.default_value.is_null())
            .map(|f| (f.field.clone(), f.default_value.clone()))
            .collect(),
    };
    given.extend(sent.clone());
    let form = evaluate(c, &given, now);
    let bad = refusals(c, (stored, kept), &sent, &form, now);
    if !bad.is_empty() {
        return Err(ApiError::Invalid(bad));
    }
    // A field is written only when a formula gives it a value or a `set` rule applies now (`form.set`, found through the
    // registry, not by name), and only when that value is not the stored one: a rule never writes a column nobody changed.
    let derived = calculated
        .iter()
        .copied()
        .chain(form.set.iter().map(String::as_str));
    let mut out = sent;
    for field in derived {
        let value = form.values.get(field).cloned().unwrap_or(Value::Null);
        let same = is_number(c.field(field)).then_some(same_binary as Same);
        // The client's value never survives for a field a rule or formula gives: a rule value equal to the stored one writes nothing.
        out.remove(field);
        if changed(stored.and_then(|s| s.get(field)), Some(&value), same) {
            out.insert(field.to_string(), value);
        }
    }
    Ok(out)
}
