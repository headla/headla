//! What the kinds that hold many targets share (one-to-many and many-to-many): reading a written value as a nested
//! change, and putting found targets back as a list. Not a registry entry: a kind module in `relations/` uses it.

use crate::error::ApiResult;
use crate::items::told;
use crate::items::value::invalid;
use crate::items::Item;
use crate::items::Key;
use crate::model::relations::Nested;
use crate::model::Field;
use serde_json::Value;
use std::collections::HashMap;

fn sort_list(list: &[Value], n: &mut Nested) -> Result<(), String> {
    for v in list {
        match v {
            Value::Object(o) if o.get("id").is_some_and(|id| !id.is_null()) => {
                n.update.push(v.clone())
            }
            Value::Object(_) => n.create.push(v.clone()),
            Value::Number(_) | Value::String(_) => n.link.push(v.clone()),
            _ => return Err("A list holds keys and items.".into()),
        }
    }
    Ok(())
}

fn keys_of(v: Option<&Value>, name: &str) -> Result<Vec<Value>, String> {
    match v {
        None | Some(Value::Null) => Ok(vec![]),
        Some(Value::Array(a)) if a.iter().all(|k| k.is_number() || k.is_string()) => Ok(a.clone()),
        Some(_) => Err(format!("\"{name}\" is a list of keys.")),
    }
}

fn items_of(v: Option<&Value>, name: &str) -> Result<Vec<Value>, String> {
    match v {
        None | Some(Value::Null) => Ok(vec![]),
        Some(Value::Array(a)) if a.iter().all(Value::is_object) => Ok(a.clone()),
        Some(_) => Err(format!("\"{name}\" is a list of items.")),
    }
}

/// A list names the whole set (keys link, items with an `id` update, items without create); an object
/// `{create, update, link, unlink}` changes the set. Null or an empty list clears it.
pub fn parse_many(value: &Value) -> Result<Nested, String> {
    let mut n = Nested::default();
    match value {
        Value::Null => n.replace = true,
        Value::Array(list) => {
            n.replace = true;
            sort_list(list, &mut n)?;
        }
        Value::Object(o) => {
            if let Some(bad) = o
                .keys()
                .find(|k| !["create", "update", "link", "unlink"].contains(&k.as_str()))
            {
                return Err(format!(
                    "\"{bad}\" is not a change of a list.",
                    bad = told(bad)
                ));
            }
            n.create = items_of(o.get("create"), "create")?;
            n.update = items_of(o.get("update"), "update")?;
            n.link = keys_of(o.get("link"), "link")?;
            n.unlink = keys_of(o.get("unlink"), "unlink")?;
            if n.update
                .iter()
                .any(|u| u.get("id").is_none_or(Value::is_null))
            {
                return Err("An item to update needs its \"id\".".into());
            }
        }
        _ => return Err("Give a list of keys and items, or an object of changes.".into()),
    }
    Ok(n)
}

/// A field that holds one target: a key links it, an item with an `id` updates it (and links it), an item without one creates
/// it, null unlinks. The value names the whole set, so what was linked before and is not named is unlinked. An `id` that is no key
/// is kept as it is: [`related_key`] refuses it in the words of the related collection's kind.
pub fn parse_one(value: &Value) -> Result<Nested, String> {
    let mut n = Nested {
        replace: true,
        ..Nested::default()
    };
    match value {
        Value::Null => {}
        Value::Number(_) | Value::String(_) => n.link.push(value.clone()),
        Value::Object(o) => match o.get("id") {
            Some(Value::Null) | None => n.create.push(value.clone()),
            Some(id) => {
                n.link.push(id.clone());
                n.update.push(value.clone());
            }
        },
        _ => return Err("Give the key of an item, an item to make, or null.".into()),
    }
    Ok(n)
}

/// The key a nested change of field `f` of `coll` names: a key of the related collection's kind, else the error at the field that a
/// plain link with such a value gets (issue #996).
pub fn related_key(coll: &str, f: &Field, v: &Value) -> ApiResult<Key> {
    let kind = f.related_key.unwrap_or_default();
    kind.key_of(v)
        .ok_or_else(|| invalid(coll, f, &format!("must be {}", kind.described())))
}

/// The keys found in `column` of link rows, each once, in order.
pub fn column_keys(rows: &[Item], column: &str) -> Vec<Key> {
    let mut ids: Vec<Key> = rows
        .iter()
        .filter_map(|r| r.get(column).and_then(Key::read_value))
        .collect();
    ids.sort_unstable();
    ids.dedup();
    ids
}

/// The target found for the one key a row holds, or null when there is none (hidden, deleted) or no key.
pub fn attach_one(raw: &Value, found: &HashMap<Key, Value>) -> Value {
    Key::read_value(raw)
        .and_then(|id| found.get(&id).cloned())
        .unwrap_or(Value::Null)
}

/// A list of the targets found for a list of keys; a key with no target found (hidden, deleted) is left out.
pub fn attach_list(raw: &Value, found: &HashMap<Key, Value>) -> Value {
    Value::Array(
        raw.as_array()
            .into_iter()
            .flatten()
            .filter_map(|k| Key::read_value(k).and_then(|id| found.get(&id).cloned()))
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn a_list_names_the_whole_set_and_sorts_keys_new_items_and_changed_items() {
        let n = parse_many(&json!([3, "4", {"name": "new"}, {"id": 5, "name": "old"}])).unwrap();
        assert!(n.replace);
        assert_eq!(n.link, vec![json!(3), json!("4")]);
        assert_eq!(n.create, vec![json!({"name": "new"})]);
        assert_eq!(n.update, vec![json!({"id": 5, "name": "old"})]);
    }

    #[test]
    fn one_target_is_linked_made_changed_or_cleared() {
        let linked = parse_one(&json!(4)).unwrap();
        assert!(linked.replace && linked.link == vec![json!(4)] && linked.create.is_empty());
        let made = parse_one(&json!({"bio": "x"})).unwrap();
        assert!(made.replace && made.create.len() == 1 && made.link.is_empty());
        let changed = parse_one(&json!({"id": 3, "bio": "y"})).unwrap();
        assert_eq!((changed.link, changed.update.len()), (vec![json!(3)], 1));
        let cleared = parse_one(&json!(null)).unwrap();
        assert!(cleared.replace && cleared.link.is_empty() && cleared.create.is_empty());
        for bad in [json!(true), json!([1])] {
            assert!(parse_one(&bad).is_err(), "{bad}");
        }
        // Any other id is kept, and refused as a key in the words of the related collection's kind (issue #1087).
        for id in [json!({"x": 1}), json!([1]), json!(true)] {
            let n = parse_one(&json!({"id": id, "bio": "y"})).unwrap();
            assert_eq!((&n.link, n.update.len()), (&vec![id.clone()], 1));
            let mut f = Field::new("profile", crate::model::types::o2o::TYPE);
            f.related_key = Some(crate::model::key_kinds::uuid::kind());
            let refused = related_key("users", &f, &n.link[0]).unwrap_err();
            let why = "Value for field \"profile\" in collection \"users\" must be a UUID.";
            assert_eq!(refused, crate::ApiError::field("profile", why), "{id}");
        }
    }

    #[test]
    fn null_and_an_empty_list_clear_the_set() {
        for v in [json!(null), json!([])] {
            let n = parse_many(&v).unwrap();
            assert!(n.replace && n.link.is_empty() && n.create.is_empty());
        }
    }

    #[test]
    fn an_object_changes_the_set_without_naming_all_of_it() {
        let n = parse_many(&json!({"link": [1], "unlink": [2], "create": [{"a": 1}]})).unwrap();
        assert!(!n.replace);
        assert_eq!((n.link, n.unlink), (vec![json!(1)], vec![json!(2)]));
        assert_eq!(n.create.len(), 1);
    }

    #[test]
    fn a_value_that_is_not_a_change_is_refused_with_what_is_wrong() {
        for v in [
            json!(7),
            json!(true),
            json!([[1]]),
            json!([null]),
            json!({"drop": [1]}),
            json!({"link": "x"}),
            json!({"update": [{"name": "no id"}]}),
            json!({"create": [3]}),
        ] {
            assert!(parse_many(&v).is_err(), "{v}");
        }
    }

    // Closest test: `whole_numbers_accept_numbers_and_numeric_text` in `items/value_tests.rs`, which reads the value of a plain link;
    // this holds the two refusals together.
    #[test]
    fn a_related_key_is_read_in_the_kind_of_the_related_collection() {
        use crate::model::key_kinds::{number, text, uuid};
        let u = "0190c0de-0000-7000-8000-000000000001";
        let mut f = Field::new("author", crate::model::types::m2o::TYPE);
        for (kind, right, wrong) in [
            (None, json!("7"), json!("abc")),
            (Some(number::kind()), json!(7), json!(u)),
            (Some(number::kind()), json!(7), json!(1e40)),
            (Some(uuid::kind()), json!(u), json!(7)),
            (Some(text::kind()), json!("abc"), json!(7)),
        ] {
            f.related_key = kind;
            assert_eq!(
                related_key("posts", &f, &right).ok(),
                Key::read_value(&right)
            );
            let refused = related_key("posts", &f, &wrong).unwrap_err();
            assert_eq!(refused.field_errors()[0].field, "author");
            let plain = crate::items::coerce("posts", &f, wrong);
            assert_eq!(plain, Err(refused), "as a plain link says it");
        }
    }

    #[test]
    fn keys_are_each_once_and_targets_replace_keys_in_order() {
        let row = |v: Value| -> Item { serde_json::from_value(v).unwrap_or_default() };
        let rows = [
            row(json!({"t": 3})),
            row(json!({"t": 1})),
            row(json!({"t": 3})),
            row(json!({"t": null})),
        ];
        assert_eq!(
            column_keys(&rows, "t"),
            vec![Key::Number(1), Key::Number(3)]
        );
        let found = HashMap::from([
            (Key::Number(1), json!({"n": "a"})),
            (Key::Number(3), json!({"n": "c"})),
        ]);
        assert_eq!(
            attach_list(&json!([3, 2, 1]), &found),
            json!([{"n": "c"}, {"n": "a"}])
        );
        assert_eq!(attach_list(&json!(null), &found), json!([]));
    }
}
