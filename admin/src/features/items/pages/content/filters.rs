//! The state of the filter builder and the filter JSON it makes (issue #40): a list of conditions, each on a field with a condition (an operator of
//! the filter language, or "in the last days") and its values. The conditions are joined with AND; those that share an `or` number are one group
//! joined with OR: `{"_and": [{status: {_eq: "draft"}}, {"_or": [{views: {_lt: "50"}}, {views: {_gt: "900"}}]}]}`. The JSON the API gets is the
//! language it has always had; [`from_json`] reads it back into the state.

use crate::i18n::zone::today;
use headla_core::time::Date;
use serde_json::{json, Map, Value};

/// The condition that is not an operator: "in the last N days", made into a date when the filter is sent.
pub const LAST_DAYS: &str = "last_days";

/// Separates the values of a condition that has several (between two days, any of some choices).
const SEP: char = '\u{1f}';

/// One condition of the filter.
#[derive(Clone, PartialEq, Debug, Default)]
pub struct Filter {
    pub field: String,
    /// An operator of the filter language (`_eq`), or [`LAST_DAYS`].
    pub op: String,
    /// The values, joined: one for most conditions, two for between, a list for any of, none for is empty.
    pub value: String,
    /// The group of alternatives it belongs to (OR); 0 is a condition of its own.
    pub or: u8,
}

impl Filter {
    /// A condition from its parts.
    pub fn of(field: &str, op: &str, values: &[String], or: u8) -> Filter {
        Filter {
            field: field.into(),
            op: op.into(),
            value: values.join(&SEP.to_string()),
            or,
        }
    }

    /// An operator that is "is empty" or "is not empty" takes no value.
    pub fn takes_value(op: &str) -> bool {
        headla_core::items::operators::takes_value(op)
    }

    /// The values the condition holds.
    pub fn values(&self) -> Vec<String> {
        if self.value.is_empty() {
            vec![]
        } else {
            self.value.split(SEP).map(String::from).collect()
        }
    }

    /// The condition as the filter language writes it: `{field: {op: value}}`.
    fn condition(&self, today: Date) -> Value {
        let values = self.values();
        let (op, value) = match self.op.as_str() {
            "_between" | "_not_between" | "_in" | "_not_in" => (self.op.as_str(), json!(values)),
            LAST_DAYS => {
                let days: i64 = values.first().and_then(|d| d.parse().ok()).unwrap_or(0);
                ("_gte", json!(today.add_days(-days).iso()))
            }
            op if Filter::takes_value(op) => {
                (op, json!(values.first().cloned().unwrap_or_default()))
            }
            op => (op, json!(true)),
        };
        json!({ self.field.clone(): { op: value } })
    }
}

/// The filter JSON of the conditions, for a given day (the day "the last days" count back from).
pub fn to_json(filters: &[Filter], today: Date) -> Value {
    let mut parts: Vec<Value> = vec![];
    let mut seen: Vec<u8> = vec![];
    for f in filters {
        if f.or == 0 {
            parts.push(f.condition(today));
        } else if !seen.contains(&f.or) {
            seen.push(f.or);
            let group: Vec<Value> = filters
                .iter()
                .filter(|g| g.or == f.or)
                .map(|g| g.condition(today))
                .collect();
            parts.push(json!({ "_or": group }));
        }
    }
    json!({ "_and": parts })
}

/// The filter JSON of the conditions, as of today.
pub fn filter_json(filters: &[Filter]) -> Value {
    to_json(filters, today())
}

/// The longest the filters may be in the address of a request, in bytes: three quarters of the longest address the server reads (issue #1861),
/// so the columns, the sort and the search have room beside them.
const LONGEST: usize = 24 * 1024;

/// Do the filters ask for more than one request may carry?
pub fn too_long(filters: &[Filter]) -> bool {
    filters.len() > headla_core::items::MOST_CONDITIONS
        || crate::api::enc(&filter_json(filters).to_string()).len() > LONGEST
}

/// The text of a value in a filter: a string, a number or a flag.
#[cfg_attr(not(test), allow(dead_code))]
fn text_of(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

/// The values of a condition written in the filter language.
#[cfg_attr(not(test), allow(dead_code))]
fn values_of(op: &str, v: &Value) -> Vec<String> {
    match v {
        Value::Array(list) => list.iter().map(text_of).collect(),
        Value::Bool(_) if !Filter::takes_value(op) => vec![],
        other => vec![text_of(other)],
    }
}

/// The conditions of one `{field: {op: value, …}}` object (several operators are several conditions).
#[cfg_attr(not(test), allow(dead_code))]
fn conditions_of(object: &Map<String, Value>, or: u8, out: &mut Vec<Filter>) {
    for (field, ops) in object.iter().filter(|(k, _)| !k.starts_with('_')) {
        match ops {
            Value::Object(ops) => {
                for (op, v) in ops.iter().filter(|(k, _)| k.starts_with('_')) {
                    out.push(Filter::of(field, op, &values_of(op, v), or));
                }
            }
            plain => out.push(Filter::of(field, "_eq", &values_of("_eq", plain), or)),
        }
    }
}

/// The conditions of a filter written in the filter language: what [`to_json`] makes, and a filter someone else wrote (`_and` inside `_and`
/// is flattened; an `_or` is a group). What the builder cannot show (a relational filter) is left out.
// Reading the language back is what a saved view will do (issue #15), and what the tests of the state do now.
#[cfg_attr(not(test), allow(dead_code))]
pub fn from_json(filter: &Value) -> Vec<Filter> {
    let mut out = vec![];
    let mut next = 1u8;
    read_group(filter, &mut out, &mut next);
    out
}

#[cfg_attr(not(test), allow(dead_code))]
fn read_group(filter: &Value, out: &mut Vec<Filter>, next: &mut u8) {
    let Some(object) = filter.as_object() else {
        return;
    };
    conditions_of(object, 0, out);
    if let Some(list) = object.get("_and").and_then(Value::as_array) {
        for item in list {
            read_group(item, out, next);
        }
    }
    if let Some(list) = object.get("_or").and_then(Value::as_array) {
        let id = *next;
        *next = next.saturating_add(1);
        for item in list.iter().filter_map(Value::as_object) {
            conditions_of(item, id, out);
        }
    }
}

#[cfg(test)]
#[path = "filters_tests.rs"]
mod tests;
