//! The condition of a row policy, read for a renamed field: the key is written new where the condition names it.

use crate::model::Snapshot;
use serde_json::{Map, Value};

/// A filter of `coll` with the key `old` of `target.0` written `new`: in this collection, and inside a relation in the collection it
/// points at. `before` says which keys are relations. The operators, the values and every other key stay.
pub fn rename_in_filter(
    before: &Snapshot,
    coll: &str,
    filter: &Value,
    target: (&str, &str, &str),
) -> Value {
    let Value::Object(o) = filter else {
        return filter.clone();
    };
    let mut out = Map::new();
    for (key, value) in o {
        if key == "_and" || key == "_or" {
            let subs = value
                .as_array()
                .into_iter()
                .flatten()
                .map(|f| rename_in_filter(before, coll, f, target))
                .collect();
            out.insert(key.clone(), Value::Array(subs));
            continue;
        }
        let (func, name) = split_function(key);
        let related = before
            .collection(coll)
            .and_then(|c| c.field(name))
            .and_then(|f| f.related_collection.clone());
        let value = match (&related, value) {
            (Some(rel), Value::Object(inner)) if inner.keys().any(|k| !k.starts_with('_')) => {
                rename_in_filter(before, rel, value, target)
            }
            _ => value.clone(),
        };
        let renamed = if coll == target.0 && name == target.1 {
            target.2
        } else {
            name
        };
        let key = match func {
            Some(f) => format!("{f}({renamed})"),
            None => renamed.to_string(),
        };
        out.insert(key, value);
    }
    Value::Object(out)
}

/// `year(published)` is (Some("year"), "published"); a plain key is (None, key).
fn split_function(key: &str) -> (Option<&str>, &str) {
    match key.split_once('(') {
        Some((f, rest)) if rest.ends_with(')') => (Some(f), &rest[..rest.len() - 1]),
        _ => (None, key),
    }
}
