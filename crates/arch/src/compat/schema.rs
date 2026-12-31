//! Is a JSON Schema of the branch still the schema of the last release? A schema that clients send (a request) may only
//! accept more; a schema that clients read (an answer) may only promise more. Added fields pass; a field removed, a type
//! narrowed, a value no longer allowed or a new required input does not.

use super::policy::Breaking;
use serde_json::Value;
use std::collections::BTreeSet;

/// Which way the schema is used: sent by the client, or answered by the server.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Request,
    Response,
}

/// The two documents, to resolve `$ref`s in each.
#[derive(Clone, Copy)]
pub struct Docs<'a> {
    pub old: &'a Value,
    pub new: &'a Value,
}

const DEPTH: usize = 12;

/// The schema a `$ref` points at (the schema itself when it is no reference).
pub fn resolve<'a>(doc: &'a Value, schema: &'a Value) -> &'a Value {
    let mut at = schema;
    for _ in 0..DEPTH {
        let Some(pointer) = at
            .get("$ref")
            .and_then(Value::as_str)
            .and_then(|r| r.strip_prefix('#'))
        else {
            return at;
        };
        match doc.pointer(pointer) {
            Some(next) => at = next,
            None => return at,
        }
    }
    at
}

/// The schema with its `allOf` members merged in: their properties and required lists.
fn merged(doc: &Value, schema: &Value) -> Value {
    let schema = resolve(doc, schema);
    let Some(members) = schema.get("allOf").and_then(Value::as_array) else {
        return schema.clone();
    };
    let mut out = schema.clone();
    if let Some(map) = out.as_object_mut() {
        map.remove("allOf");
    }
    for member in members {
        let member = merged(doc, member);
        for key in ["properties", "required"] {
            let Some(from) = member.get(key) else {
                continue;
            };
            match (out.get_mut(key), from) {
                (Some(Value::Object(into)), Value::Object(add)) => into.extend(add.clone()),
                (Some(Value::Array(into)), Value::Array(add)) => into.extend(add.clone()),
                _ => out[key] = from.clone(),
            }
        }
        if out.get("type").is_none() {
            if let Some(t) = member.get("type") {
                out["type"] = t.clone();
            }
        }
    }
    out
}

/// The types a schema allows (`nullable` adds `null`); empty when it does not say.
fn types(schema: &Value) -> BTreeSet<String> {
    let mut set: BTreeSet<String> = match schema.get("type") {
        Some(Value::String(t)) => [t.clone()].into(),
        Some(Value::Array(all)) => all
            .iter()
            .filter_map(|t| t.as_str().map(String::from))
            .collect(),
        _ => BTreeSet::new(),
    };
    if schema.get("nullable") == Some(&Value::Bool(true)) && !set.is_empty() {
        set.insert("null".into());
    }
    set
}

/// Does a client that handles `from` handle `to`? (`integer` is a kind of `number`.)
fn type_fits(from: &BTreeSet<String>, to: &BTreeSet<String>) -> bool {
    to.iter()
        .all(|t| from.contains(t) || (t == "integer" && from.contains("number")))
}

fn compare_types(old: &Value, new: &Value, side: Side, at: &str, out: &mut Vec<Breaking>) {
    let (a, b) = (types(old), types(new));
    if a.is_empty() || b.is_empty() {
        return;
    }
    // A request may accept more types; an answer may only be some of the types it was.
    let fits = match side {
        Side::Request => type_fits(&b, &a),
        Side::Response => type_fits(&a, &b),
    };
    if !fits {
        let name = |s: &BTreeSet<String>| s.iter().cloned().collect::<Vec<_>>().join(" or ");
        out.push(Breaking::new(
            format!("{at}: the type changed from {} to {}", name(&a), name(&b)),
            None,
        ));
    }
}

fn values(schema: &Value) -> Option<Vec<&Value>> {
    schema
        .get("enum")
        .and_then(Value::as_array)
        .map(|v| v.iter().collect())
}

fn compare_enum(old: &Value, new: &Value, side: Side, at: &str, out: &mut Vec<Breaking>) {
    let (a, b) = (values(old), values(new));
    let wrong = match (side, a, b) {
        (Side::Request, Some(a), Some(b)) => a.iter().any(|v| !b.contains(v)),
        (Side::Request, None, Some(_)) => true,
        (Side::Response, Some(a), Some(b)) => b.iter().any(|v| !a.contains(v)),
        (Side::Response, Some(_), None) => true,
        _ => false,
    };
    if wrong {
        out.push(Breaking::new(
            format!("{at}: the values it allows changed"),
            None,
        ));
    }
}

/// A request that now has a limit the last release did not have, or a tighter one.
fn compare_limits(old: &Value, new: &Value, at: &str, out: &mut Vec<Breaking>) {
    for (key, tighter_when_bigger) in [
        ("minimum", true),
        ("minLength", true),
        ("minItems", true),
        ("maximum", false),
        ("maxLength", false),
        ("maxItems", false),
    ] {
        let a = old.get(key).and_then(Value::as_f64);
        let b = new.get(key).and_then(Value::as_f64);
        let tighter = match (a, b) {
            (None, Some(_)) => true,
            (Some(a), Some(b)) => b != a && (b > a) == tighter_when_bigger,
            _ => false,
        };
        if tighter {
            out.push(Breaking::new(format!("{at}: {key} is stricter"), None));
        }
    }
    for key in ["pattern", "format"] {
        if new.get(key).is_some() && new.get(key) != old.get(key) {
            out.push(Breaking::new(format!("{at}: {key} is stricter"), None));
        }
    }
}

fn names(schema: &Value, key: &str) -> BTreeSet<String> {
    match schema.get(key) {
        Some(Value::Object(m)) => m.keys().cloned().collect(),
        Some(Value::Array(a)) => a
            .iter()
            .filter_map(|v| v.as_str().map(String::from))
            .collect(),
        _ => BTreeSet::new(),
    }
}

fn compare_properties(
    docs: Docs,
    (old, new): (&Value, &Value),
    side: Side,
    at: &str,
    out: &mut Vec<Breaking>,
) {
    let (old_required, new_required) = (names(old, "required"), names(new, "required"));
    let new_props = new.get("properties").and_then(Value::as_object);
    let old_props = old.get("properties").and_then(Value::as_object);
    for (name, old_prop) in old_props.into_iter().flatten() {
        let here = format!("{at}.{name}");
        match new_props.and_then(|p| p.get(name)) {
            None => {
                let old_prop = resolve(docs.old, old_prop);
                let announced = old_prop.get("deprecated") == Some(&Value::Bool(true));
                out.push(Breaking::new(
                    format!("{here} was removed"),
                    Some(announced),
                ));
            }
            Some(new_prop) => {
                compare(docs, old_prop, new_prop, side, &here, 0, out);
                if side == Side::Response
                    && old_required.contains(name)
                    && !new_required.contains(name)
                {
                    out.push(Breaking::new(
                        format!("{here} is not always there any more"),
                        None,
                    ));
                }
            }
        }
    }
    if side == Side::Request {
        for name in new_required.difference(&old_required) {
            out.push(Breaking::new(
                format!("{at}.{name} is a new required input"),
                None,
            ));
        }
    }
}

/// The forms a schema allows: its `oneOf` or `anyOf` variants, or the schema itself.
fn variants(doc: &Value, schema: &Value) -> Vec<Value> {
    let schema = merged(doc, schema);
    for key in ["oneOf", "anyOf"] {
        if let Some(list) = schema.get(key).and_then(Value::as_array) {
            return list.clone();
        }
    }
    vec![schema]
}

fn compare_variants(
    docs: Docs,
    (old, new): (&Value, &Value),
    side: Side,
    at: &str,
    out: &mut Vec<Breaking>,
) {
    let (a, b) = (variants(docs.old, old), variants(docs.new, new));
    let fits = |x: &Value, y: &Value| {
        let mut sub = vec![];
        compare(docs, x, y, side, at, DEPTH / 2, &mut sub);
        sub.is_empty()
    };
    // A request must still take every form it took; an answer may only give forms it gave.
    let ok = match side {
        Side::Request => a.iter().all(|x| b.iter().any(|y| fits(x, y))),
        Side::Response => b.iter().all(|y| a.iter().any(|x| fits(x, y))),
    };
    if !ok {
        out.push(Breaking::new(
            format!("{at}: a form it takes or gives changed"),
            None,
        ));
    }
}

fn is_choice(schema: &Value) -> bool {
    schema.get("oneOf").is_some() || schema.get("anyOf").is_some()
}

/// Compare the schema `old` of the last release with `new` of this branch, adding what breaks to `out`.
pub fn compare(
    docs: Docs,
    old: &Value,
    new: &Value,
    side: Side,
    at: &str,
    depth: usize,
    out: &mut Vec<Breaking>,
) {
    if depth > DEPTH {
        return;
    }
    let (o, n) = (merged(docs.old, old), merged(docs.new, new));
    if is_choice(&o) || is_choice(&n) {
        return compare_variants(docs, (&o, &n), side, at, out);
    }
    compare_types(&o, &n, side, at, out);
    compare_enum(&o, &n, side, at, out);
    if side == Side::Request {
        compare_limits(&o, &n, at, out);
    }
    compare_properties(docs, (&o, &n), side, at, out);
    if let (Some(a), Some(b)) = (o.get("items"), n.get("items")) {
        compare(docs, a, b, side, &format!("{at}[]"), depth + 1, out);
    }
}
