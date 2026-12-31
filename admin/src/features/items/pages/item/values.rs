//! Item values as form text and back: loading an item into the form, building
//! the payload, and the options of relation fields.

use crate::app::state::{CollectionInfo, FieldInfo};
use crate::i18n::numbers::written_out;
use crate::i18n::{isolate, t};
use crate::presentation::controls;
use headla_core::items::decimal::Decimal;
use headla_core::Key;
use headla_wire::items::Item;
use serde_json::{Map, Value};
use std::collections::HashMap;

/// A value as the text an input shows.
pub fn to_text(f: &FieldInfo, v: &Value) -> String {
    if let Some(text) = f.plain_text(v) {
        return text;
    }
    match v {
        Value::Bool(b) => b.to_string(),
        // A decimal is written out (`0.000002`): JSON prints a very small or very large one with an exponent, which the form cannot read.
        Value::Number(n) if f.kind == "float" => written_out(n),
        Value::Number(n) => n.to_string(),
        Value::Array(keys) if f.holds_many() => keys_text(keys),
        other if f.kind == "json" => serde_json::to_string_pretty(other).unwrap_or_default(),
        other => other.to_string(),
    }
}

/// The keys a field that holds many items has, as the list the form keeps (`["1","2"]`).
fn keys_text(keys: &[Value]) -> String {
    let words: Vec<String> = keys
        .iter()
        .filter_map(|k| Key::read_value(k).map(|k| k.to_string()))
        .collect();
    serde_json::to_string(&words).unwrap_or_else(|_| "[]".into())
}

/// The form text of every field: the item's values, else the defaults.
pub fn form_of(info: &CollectionInfo, item: Option<&Item>) -> HashMap<String, String> {
    info.fields
        .iter()
        .map(|f| {
            let v = item
                .map(|i| i.field(&f.field).clone())
                .unwrap_or_else(|| f.default_value.clone());
            let text = if f.kind == "boolean" && v.is_null() {
                "false".to_string()
            } else {
                to_text(f, &v)
            };
            (f.field.clone(), text)
        })
        .collect()
}

/// The value a person put in, or what is wrong with it: the control judges it first.
pub(super) fn value_of(f: &FieldInfo, t: String) -> Result<Value, String> {
    match controls::view(&f.control).problem(f, &t) {
        Some(wrong) => Err(wrong),
        None => stored_value(f, t),
    }
}

/// The value the form's text stands for, not judged by the control: what the item already holds may be off the control's scale (its
/// options were changed, or the API put it there), and it neither keeps the person from saving something else nor disappears.
pub(super) fn stored_value(f: &FieldInfo, t: String) -> Result<Value, String> {
    let label = isolate(&f.title());
    Ok(match f.kind.as_str() {
        "boolean" => Value::Bool(t == "true"),
        "o2m" | "m2m" => keys_value(f, &t, &label)?,
        "o2o" | "o2o-inverse" => one_value(f, &t, &label)?,
        _ if t.trim().is_empty() => Value::Null,
        "integer" => Value::from(
            t.trim()
                .parse::<i64>()
                .map_err(|_| t!("items-item-has-to-be-whole-number", label = label))?,
        ),
        // A link holds the key of the linked item, of the kind of its collection's keys (issues #286, #509, #977).
        "m2o" => key_of(f, &t, &label)?,
        // A decimal travels as the text it was typed as (`19.99`, `1234.50`), never through a float.
        "float" => Value::String(
            Decimal::parse(&t)
                .ok_or_else(|| t!("items-item-has-to-be-number", label = label))?
                .text(),
        ),
        "json" => serde_json::from_str(&t).map_err(|e| {
            t!(
                "access-roles-isn-t-valid-json",
                label = label,
                e = isolate(&e.to_string())
            )
        })?,
        _ => Value::String(t),
    })
}

/// The keys the form holds for a field that holds many items, as the list that names the whole set.
fn keys_value(f: &FieldInfo, text: &str, label: &str) -> Result<Value, String> {
    let words: Vec<String> = if text.trim().is_empty() {
        vec![]
    } else {
        serde_json::from_str(text).map_err(|_| t!("items-item-has-to-be-list-of", label = label))?
    };
    words
        .iter()
        .map(|w| {
            f.link_key(w)
                .map(Value::from)
                .ok_or_else(|| t!("items-item-has-to-be-list-of", label = label))
        })
        .collect::<Result<Vec<Value>, String>>()
        .map(Value::Array)
}

/// A field that holds one linked item: its key, an item to make (the JSON the control keeps), or nothing.
fn one_value(f: &FieldInfo, text: &str, label: &str) -> Result<Value, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(Value::Null);
    }
    if t.starts_with('{') {
        return serde_json::from_str(t)
            .map_err(|_| t!("items-item-has-item-that-is-not", label = label));
    }
    key_of(f, t, label)
}

/// The key of a linked item typed or chosen in the form, as the API takes it: a key of the kind of the linked collection's keys (a
/// number, a UUID or a text key; issues #509, #977).
fn key_of(f: &FieldInfo, text: &str, label: &str) -> Result<Value, String> {
    f.link_key(text)
        .map(Value::from)
        .ok_or_else(|| t!("items-item-has-to-name-an-item", label = label))
}

/// The item to save, new (`new`) or saved: every field the person may write there, where a field the person may not read goes only
/// when it is one of the `changed` fields (`changes::changed`), so a save never changes a value the person did not touch (issue #589).
pub fn payload(
    info: &CollectionInfo,
    form: &HashMap<String, String>,
    new: bool,
    changed: &[String],
) -> Result<Item, String> {
    let mut out = Map::new();
    let sent = |f: &&FieldInfo| f.rights.sent(new, changed.contains(&f.field));
    for f in info.fields.iter().filter(|f| !f.automatic()).filter(sent) {
        let text = form.get(&f.field).cloned().unwrap_or_default();
        let value = if new || changed.contains(&f.field) {
            value_of(f, text)?
        } else {
            stored_value(f, text)?
        };
        out.insert(f.field.clone(), value);
    }
    out.extend(super::rows::typed_key(info, form, new).map(|k| ("id".to_string(), k)));
    Ok(Item(out))
}

#[cfg(test)]
#[path = "values_tests.rs"]
mod tests;
