//! The walk of old keys through a request (issue #224): every key a request names is read in the collection it belongs to, and a key
//! that is a relation leads to the collection it points at. So a dotted path (`author.mentor.nick`) and a nested filter (JSON or bracket
//! form) are read through the aliases of the collection each key is in; `body.rs` reads a write the same way. An aggregate names fields of the
//! collection itself only (the server refuses a path through a relation there). An unknown key, a `*` and an old key of another
//! collection are left as they are, and so is the old key of a field the caller may not use ([`Sight`]).

use super::sight::Sight;
use super::KeyAlias;
use crate::items::{bracket_path, json_param};
use serde_json::{Map, Value};

/// Notes an alias the request used, or one that was refused, once.
pub(super) fn note(noted: &mut Vec<KeyAlias>, alias: &KeyAlias) {
    if !noted.contains(alias) {
        noted.push(alias.clone());
    }
}

/// A field key of `collection` the aliases know, as its current key.
pub(super) fn field_now(
    sight: &Sight<'_>,
    collection: &str,
    key: &str,
    now: i64,
    used: &mut Vec<KeyAlias>,
) -> String {
    match sight.field_alias(collection, key, now) {
        Some(a) => {
            note(used, a);
            a.new_key.clone()
        }
        None => key.to_string(),
    }
}

/// The key `key` of the object `sent` in `collection`, as its current key. The old and the new key of a field in one object, or two of its old
/// keys, are one key given twice (issues #1582 and #1623): when the current key is in `sent` or was `read` before, the old one stays as it was
/// sent, and the route refuses it as a field that is not there.
pub(super) fn key_once_now(
    sight: &Sight<'_>,
    collection: &str,
    key: &str,
    (sent, read): (&Map<String, Value>, &Map<String, Value>),
    now: i64,
    used: &mut Vec<KeyAlias>,
) -> String {
    let current = field_now(sight, collection, key, now, used);
    if current != key && (sent.contains_key(&current) || read.contains_key(&current)) {
        return key.to_string();
    }
    current
}

/// A dotted path from `collection` (`author.mentor.nick`): each word is a field of the collection the words before it lead to.
/// A `*` or a word after a key that is not a relation is left as it is.
fn walk_path(
    sight: &Sight<'_>,
    collection: Option<&str>,
    path: &str,
    now: i64,
    used: &mut Vec<KeyAlias>,
) -> String {
    let mut at = collection.map(String::from);
    let mut words = Vec::new();
    for word in path.split('.') {
        let key = match at.as_deref() {
            Some(c) if word != "*" => field_now(sight, c, word, now, used),
            _ => word.to_string(),
        };
        at = at
            .as_deref()
            .filter(|_| word != "*")
            .and_then(|c| sight.related(c, &key));
        words.push(key);
    }
    words.join(".")
}

/// One word of `fields` or `sort` (`-author.nick` for a descending sort), read from `collection`.
fn path_now(
    sight: &Sight<'_>,
    collection: &str,
    word: &str,
    now: i64,
    used: &mut Vec<KeyAlias>,
) -> String {
    let (sign, rest) = word.strip_prefix('-').map_or(("", word), |r| ("-", r));
    format!(
        "{sign}{}",
        walk_path(sight, Some(collection), rest, now, used)
    )
}

/// A comma list of paths (`fields`, `sort`), each read from `collection`.
fn list_now(
    sight: &Sight<'_>,
    collection: &str,
    list: &str,
    now: i64,
    used: &mut Vec<KeyAlias>,
) -> String {
    list.split(',')
        .map(|w| path_now(sight, collection, w.trim(), now, used))
        .collect::<Vec<_>>()
        .join(",")
}

/// A comma list of aggregate fields (`aggregate[sum]=views,price`): each word is a field of `collection` itself, since the server
/// refuses an aggregate through a relation.
fn words_now(
    sight: &Sight<'_>,
    collection: &str,
    list: &str,
    now: i64,
    used: &mut Vec<KeyAlias>,
) -> String {
    list.split(',')
        .map(|w| field_now(sight, collection, w.trim(), now, used))
        .collect::<Vec<_>>()
        .join(",")
}

/// `aggregate={"sum": ["views", "price"], "count": "*"}`: the fields of each function, read from `collection` itself.
fn aggregate_json_now(
    sight: &Sight<'_>,
    collection: &str,
    value: &Value,
    now: i64,
    used: &mut Vec<KeyAlias>,
) -> Value {
    let Value::Object(o) = value else {
        return value.clone();
    };
    let mut read = |f: &Value| match f {
        Value::Array(list) => Value::Array(
            list.iter()
                .map(|x| match x.as_str() {
                    Some(s) => Value::String(field_now(sight, collection, s, now, used)),
                    None => x.clone(),
                })
                .collect(),
        ),
        Value::String(s) => Value::String(words_now(sight, collection, s, now, used)),
        other => other.clone(),
    };
    Value::Object(o.iter().map(|(func, f)| (func.clone(), read(f))).collect())
}

/// The query pairs: `fields` and `sort` (also as `fields[]` and `sort[]`), `aggregate` (comma lists or JSON) and the keys of `filter`
/// read through the aliases of `collection`. A filter in brackets that the query parser refuses is left as it is (issue #1581).
pub(super) fn query_now(
    sight: &Sight<'_>,
    collection: &str,
    query: &[(String, String)],
    now: i64,
    used: &mut Vec<KeyAlias>,
) -> Vec<(String, String)> {
    query
        .iter()
        .map(|(k, v)| {
            if bracket_path(k, "filter").is_err() {
                return (k.clone(), v.clone());
            }
            if let Some(rest) = k.strip_prefix("filter[") {
                return (bracket_now(sight, collection, rest, now, used), v.clone());
            }
            if k.starts_with("aggregate[") {
                return (k.clone(), words_now(sight, collection, v, now, used));
            }
            let value = match k.as_str() {
                "fields" | "fields[]" | "sort" | "sort[]" => {
                    list_now(sight, collection, v, now, used)
                }
                "aggregate" => json_text(k, v, |j| {
                    aggregate_json_now(sight, collection, j, now, used)
                }),
                "filter" => json_text(k, v, |j| filter_now(sight, collection, j, now, used)),
                _ => v.clone(),
            };
            (k.clone(), value)
        })
        .collect()
}

/// The JSON parameter `name` read through `read`; a text the route refuses (no JSON, or a key twice in one object, issue #1582) is left as
/// it is, so the route sees what is wrong with it.
fn json_text(name: &str, text: &str, read: impl FnOnce(&Value) -> Value) -> String {
    match json_param(name, text) {
        Ok(j) => read(&j).to_string(),
        Err(_) => text.to_string(),
    }
}

/// `filter[author][old][_eq]` (the rest after `filter[`): each word that is a field is read in the collection the words before it
/// lead to; `_and`, `_or`, `_eq` and the indexes stay.
fn bracket_now(
    sight: &Sight<'_>,
    collection: &str,
    rest: &str,
    now: i64,
    used: &mut Vec<KeyAlias>,
) -> String {
    let mut at = Some(collection.to_string());
    let words: Vec<String> = rest
        .split("][")
        .map(|w| {
            let closing = if w.ends_with(']') { "]" } else { "" };
            let bare = w.trim_end_matches(']');
            let is_field = !bare.starts_with('_')
                && !bare.is_empty()
                && !bare.chars().all(|c| c.is_ascii_digit());
            if !is_field {
                return w.to_string();
            }
            let key = match at.as_deref() {
                Some(c) => field_now(sight, c, bare, now, used),
                None => bare.to_string(),
            };
            at = at.as_deref().and_then(|c| sight.related(c, &key));
            format!("{key}{closing}")
        })
        .collect();
    format!("filter[{}", words.join("]["))
}

/// The keys of a filter of `collection` read through its aliases, and of the filters of the relations it names (an object under a
/// relation key is a filter of the collection the relation points at). Operators and the values stay, and so does an old key beside the new
/// one ([`key_once_now`]).
pub(super) fn filter_now(
    sight: &Sight<'_>,
    collection: &str,
    filter: &Value,
    now: i64,
    used: &mut Vec<KeyAlias>,
) -> Value {
    let Value::Object(o) = filter else {
        return filter.clone();
    };
    let mut out = Map::new();
    for (k, v) in o {
        if k == "_and" || k == "_or" {
            let subs = match v.as_array() {
                Some(list) => Value::Array(
                    list.iter()
                        .map(|f| filter_now(sight, collection, f, now, used))
                        .collect(),
                ),
                None => v.clone(),
            };
            out.insert(k.clone(), subs);
        } else if k.starts_with('_') {
            out.insert(k.clone(), v.clone());
        } else {
            let key = key_once_now(sight, collection, k, (o, &out), now, used);
            let value = match sight.related(collection, &key) {
                Some(rel) => filter_now(sight, &rel, v, now, used),
                None => v.clone(),
            };
            out.insert(key, value);
        }
    }
    Value::Object(out)
}

#[cfg(test)]
#[path = "walk_tests.rs"]
mod tests;
