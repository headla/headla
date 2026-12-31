//! The shape of the answers: what the API really answered, reduced to the names and kinds of its fields. The OpenAPI document
//! lists routes, parameters and statuses; the fields of an answer are the shapes of `headla-wire`, and the real answers are
//! what clients read. A shape of the last release (recorded in `release/answers.json`) is compared with the shape of the same
//! answers of this branch: a field that is gone or of another kind breaks a client, a field that is new does not.

use super::policy::Breaking;
use serde_json::{json, Map, Value};
use std::collections::BTreeSet;

fn kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

fn kinds(shape: &Value) -> BTreeSet<String> {
    shape
        .get("types")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|t| t.as_str().map(String::from))
        .collect()
}

/// Two shapes of the same thing seen twice (two rows of a list): the kinds and the fields of both.
pub fn merge(a: &Value, b: &Value) -> Value {
    let types: BTreeSet<String> = kinds(a).union(&kinds(b)).cloned().collect();
    let mut out = Map::new();
    out.insert("types".into(), json!(types));
    let (fa, fb) = (a.get("fields"), b.get("fields"));
    if fa.is_some() || fb.is_some() {
        let mut fields = Map::new();
        for side in [fa, fb].into_iter().flatten().filter_map(Value::as_object) {
            for (name, shape) in side {
                let merged = match fields.get(name) {
                    Some(seen) => merge(seen, shape),
                    None => shape.clone(),
                };
                fields.insert(name.clone(), merged);
            }
        }
        out.insert("fields".into(), Value::Object(fields));
    }
    match (a.get("items"), b.get("items")) {
        (Some(x), Some(y)) => out.insert("items".into(), merge(x, y)),
        (Some(x), None) | (None, Some(x)) => out.insert("items".into(), x.clone()),
        (None, None) => None,
    };
    Value::Object(out)
}

/// The shape of a JSON value: its kind, the shapes of the fields of an object, the merged shape of the items of an array.
pub fn shape_of(v: &Value) -> Value {
    let mut out = Map::new();
    out.insert("types".into(), json!([kind(v)]));
    match v {
        Value::Object(map) => {
            let fields: Map<String, Value> =
                map.iter().map(|(k, x)| (k.clone(), shape_of(x))).collect();
            out.insert("fields".into(), Value::Object(fields));
        }
        Value::Array(items) => {
            if let Some(first) = items.first() {
                let all = items
                    .iter()
                    .skip(1)
                    .fold(shape_of(first), |s, x| merge(&s, &shape_of(x)));
                out.insert("items".into(), all);
            }
        }
        _ => {}
    }
    Value::Object(out)
}

/// What of the answer `old` of the last release a client can no longer read in `new`.
pub fn breaking(old: &Value, new: &Value, at: &str) -> Vec<Breaking> {
    let mut out = vec![];
    let (a, b) = (kinds(old), kinds(new));
    let only_null = a.len() == 1 && a.contains("null");
    if !a.is_empty() && !only_null && !b.is_subset(&a) {
        let name = |s: &BTreeSet<String>| s.iter().cloned().collect::<Vec<_>>().join(" or ");
        out.push(Breaking::new(
            format!("{at}: the kind changed from {} to {}", name(&a), name(&b)),
            None,
        ));
        return out;
    }
    let new_fields = new.get("fields").and_then(Value::as_object);
    for (name, shape) in old
        .get("fields")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        let here = format!("{at}.{name}");
        match new_fields.and_then(|f| f.get(name)) {
            None => out.push(Breaking::new(format!("{here} was removed"), None)),
            Some(now) => out.extend(breaking(shape, now, &here)),
        }
    }
    if let (Some(x), Some(y)) = (old.get("items"), new.get("items")) {
        out.extend(breaking(x, y, &format!("{at}[]")));
    }
    out
}

/// Every answer of the last release against the answer of the same request now: `old` and `new` are objects keyed by
/// `METHOD /path`. An answer that is not in `new` was not asked for; a request that is in `old` and not in `new` is a problem.
pub fn all_breaking(old: &Value, new: &Value) -> Vec<Breaking> {
    let mut out = vec![];
    let now = new.as_object();
    for (request, shape) in old.as_object().into_iter().flatten() {
        match now.and_then(|n| n.get(request)) {
            None => out.push(Breaking::new(
                format!("{request}: the answer is not recorded any more"),
                None,
            )),
            Some(s) => out.extend(breaking(shape, s, request)),
        }
    }
    out
}
