//! The body of a write read through the old keys (issue #224): its keys are read in the collection it writes, and what stands under a
//! relation key in the collection the relation points at. Two routes hold the fields one step deeper (`PATCH /items/{collection}` and the
//! schedules), and a list relation takes an object of changes besides a list (issue #1604).

use super::sight::{Sight, Use};
use super::walk::key_once_now;
use super::KeyAlias;
use crate::access::privileges::{INSERT, UPDATE};
use serde_json::{Map, Value};

/// The word of the body that holds the fields, for a route whose body is not the item itself: the batch form `{"keys", "data"}` of a `PATCH`
/// to a collection (its other form is a list of items, and that of a single-item collection sends the item), and
/// `{"action", "run_at", "changes"}` of a schedule.
fn holds_fields_under(
    single: bool,
    method: &str,
    path: &[&str],
    body: &Value,
) -> Option<&'static str> {
    match (method, path) {
        ("PATCH", [_, _, _]) if !single && !body.is_array() => Some("data"),
        ("POST", [_, _, _, _, "schedules"]) => Some("changes"),
        _ => None,
    }
}

/// The body of the request `method path` for items of `collection`: its fields read through the aliases, wherever the route holds them. The
/// words around them are not fields and stay, also when the word that holds the fields is missing.
pub(super) fn written_now(
    sight: &Sight<'_>,
    (method, path): (&str, &[&str]),
    collection: &str,
    body: &Value,
    now: i64,
    used: &mut Vec<KeyAlias>,
) -> Value {
    // A publish says which version of the draft it is for, and no field.
    if let ("POST", [_, _, _, _, "publish"]) = (method, path) {
        return body.clone();
    }
    let written = sight.snap.collection(collection);
    let single = written.is_some_and(|c| c.is_single);
    let Some(word) = holds_fields_under(single, method, path, body) else {
        return body_now(sight, collection, body, now, used);
    };
    let mut out = body.clone();
    if let Some(fields) = out.get_mut(word) {
        *fields = body_now(sight, collection, fields, now, used);
    }
    out
}

/// An object of changes of a list relation to `collection` (`parse_many` reads it): the items under `create` are made and those under
/// `update` are changed, whatever they say of their `id`. The keys under `link` and `unlink` stay.
fn changes_now(
    sight: &Sight<'_>,
    collection: &str,
    changes: &Map<String, Value>,
    now: i64,
    used: &mut Vec<KeyAlias>,
) -> Value {
    let mut out = changes.clone();
    for (word, privilege) in [("create", INSERT), ("update", UPDATE)] {
        if let Some(items) = out.get_mut(word) {
            let makes = Use::Write(privilege);
            *items = body_now(&Sight { makes, ..*sight }, collection, items, now, used);
        }
    }
    Value::Object(out)
}

/// What a write holds under a relation key that leads to `collection`: an item, or a list of items and keys. A relation to `many` items also
/// takes an object of changes.
fn nested_now(
    sight: &Sight<'_>,
    (collection, many): (&str, bool),
    value: &Value,
    now: i64,
    used: &mut Vec<KeyAlias>,
) -> Value {
    let mut read = |item: &Value| body_now(&sight.nested(item), collection, item, now, used);
    match value {
        Value::Array(list) => Value::Array(list.iter().map(read).collect()),
        Value::Object(changes) if many => changes_now(sight, collection, changes, now, used),
        item => read(item),
    }
}

/// The body of a write to `collection`: its keys read through the aliases, and the objects under a relation key (a nested write) read in
/// the collection the relation points at. An old key beside the new one stays ([`key_once_now`]).
fn body_now(
    sight: &Sight<'_>,
    collection: &str,
    body: &Value,
    now: i64,
    used: &mut Vec<KeyAlias>,
) -> Value {
    match body {
        Value::Object(o) => {
            let mut out = Map::new();
            for (k, v) in o {
                let key = key_once_now(sight, collection, k, (o, &out), now, used);
                let value = match sight.related(collection, &key) {
                    Some(rel) => {
                        let many = sight.leads_to_many(collection, &key);
                        nested_now(sight, (&rel, many), v, now, used)
                    }
                    None => v.clone(),
                };
                out.insert(key, value);
            }
            Value::Object(out)
        }
        Value::Array(list) => Value::Array(
            list.iter()
                .map(|b| body_now(sight, collection, b, now, used))
                .collect(),
        ),
        other => other.clone(),
    }
}

#[cfg(test)]
#[path = "body_tests.rs"]
mod tests;
