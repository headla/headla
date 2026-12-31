//! The OpenAPI document of the branch against the one of the last release. A route, a parameter, a request body, an answer
//! or a field that is added passes. A route removed or renamed, a parameter or field removed, a type narrowed, a value no longer
//! allowed, an answer no longer given, a changed `operationId` (see [`operation_id`]) or a new required input is a breaking
//! change. A request body described for the first time is not a new input against a release that described no bodies at all
//! (see [`body`]).

mod body;
mod operation_id;

use super::policy::Breaking;
use super::schema::{compare, resolve, Docs, Side};
use serde_json::Value;
use std::collections::BTreeMap;

pub(super) const METHODS: [&str; 8] = [
    "get", "put", "post", "delete", "options", "head", "patch", "trace",
];

/// The path with the names of its parameters left out (`/items/{collection}` is `/items/{}`): a client cannot tell them.
fn template(path: &str) -> String {
    let mut out = String::new();
    let mut inside = false;
    for c in path.chars() {
        match c {
            '{' => {
                inside = true;
                out.push_str("{}");
            }
            '}' => inside = false,
            _ if !inside => out.push(c),
            _ => {}
        }
    }
    out
}

/// A route of the document: its path (as written), its path item and its operation.
struct Route<'a> {
    path: &'a str,
    item: &'a Value,
    op: &'a Value,
}

/// Every route of the document, by `METHOD /path` with the parameter names of the path left out.
fn routes(doc: &Value) -> BTreeMap<String, Route<'_>> {
    let mut map = BTreeMap::new();
    for (path, item) in doc
        .get("paths")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
    {
        for method in METHODS {
            if let Some(op) = item.get(method) {
                let key = format!("{} {}", method.to_uppercase(), template(path));
                map.insert(key, Route { path, item, op });
            }
        }
    }
    map
}

fn marked(v: &Value) -> bool {
    v.get("deprecated") == Some(&Value::Bool(true))
}

/// Was the route announced as going away: marked `deprecated`, and its successful answers describe `Deprecation` and `Sunset`?
fn announced(op: &Value) -> bool {
    let answers = op.get("responses").and_then(Value::as_object);
    let ok = answers
        .into_iter()
        .flatten()
        .filter(|(s, _)| s.starts_with('2'));
    let described = |name: &str, answer: &Value| {
        answer
            .get("headers")
            .and_then(Value::as_object)
            .is_some_and(|h| h.keys().any(|k| k.eq_ignore_ascii_case(name)))
    };
    marked(op)
        && ok
            .into_iter()
            .all(|(_, a)| described("deprecation", a) && described("sunset", a))
}

/// A parameter: where it is, what it is called (a path parameter by its place in the path), whether it is required, and its schema.
struct Param<'a> {
    key: String,
    required: bool,
    deprecated: bool,
    schema: Option<&'a Value>,
}

fn params<'a>(doc: &'a Value, route: &Route<'a>) -> Vec<Param<'a>> {
    let own = route.op.get("parameters").and_then(Value::as_array);
    let shared = route.item.get("parameters").and_then(Value::as_array);
    let mut found: Vec<Param> = vec![];
    for raw in shared.into_iter().chain(own).flatten() {
        let p = resolve(doc, raw);
        let name = p.get("name").and_then(Value::as_str).unwrap_or("");
        let place = p.get("in").and_then(Value::as_str).unwrap_or("");
        let key = if place == "path" {
            let at = route.path.find(&format!("{{{name}}}")).unwrap_or(0);
            format!(
                "path parameter {}",
                route.path[..at].matches('{').count() + 1
            )
        } else {
            format!("{place} parameter {name}")
        };
        found.retain(|f| f.key != key);
        found.push(Param {
            key,
            required: p.get("required") == Some(&Value::Bool(true)) || place == "path",
            deprecated: marked(p),
            schema: p.get("schema"),
        });
    }
    found
}

fn compare_params(docs: Docs, (old, new): (&Route, &Route), at: &str, out: &mut Vec<Breaking>) {
    let (a, b) = (params(docs.old, old), params(docs.new, new));
    for p in &a {
        match b.iter().find(|q| q.key == p.key) {
            None => out.push(Breaking::new(
                format!("{at}: the {} was removed", p.key),
                Some(p.deprecated),
            )),
            Some(q) => {
                if q.required && !p.required {
                    out.push(Breaking::new(
                        format!("{at}: the {} is now required", p.key),
                        None,
                    ));
                }
                if let (Some(x), Some(y)) = (p.schema, q.schema) {
                    let here = format!("{at}: {}", p.key);
                    compare(docs, x, y, Side::Request, &here, 0, out);
                }
            }
        }
    }
    for q in b
        .iter()
        .filter(|q| q.required && !a.iter().any(|p| p.key == q.key))
    {
        out.push(Breaking::new(
            format!("{at}: a new required {}", q.key),
            None,
        ));
    }
}

/// The schemas of a `content` object, by media type.
fn media(holder: &Value) -> BTreeMap<&str, &Value> {
    holder
        .get("content")
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .map(|(k, v)| (k.as_str(), v))
        .collect()
}

/// Compare what two holders (a request body or an answer) carry, medium by medium.
fn compare_content(
    docs: Docs,
    (old, new): (&Value, &Value),
    side: Side,
    at: &str,
    out: &mut Vec<Breaking>,
) {
    let (a, b) = (media(resolve(docs.old, old)), media(resolve(docs.new, new)));
    for (kind, m) in &a {
        match b.get(kind) {
            None => out.push(Breaking::new(
                format!("{at}: {kind} is no longer used"),
                None,
            )),
            Some(n) => {
                if let (Some(x), Some(y)) = (m.get("schema"), n.get("schema")) {
                    compare(docs, x, y, side, &format!("{at} ({kind})"), 0, out);
                }
            }
        }
    }
}

fn answers<'a>(route: &Route<'a>) -> Option<&'a serde_json::Map<String, Value>> {
    route.op.get("responses").and_then(Value::as_object)
}

fn compare_answers(docs: Docs, (old, new): (&Route, &Route), at: &str, out: &mut Vec<Breaking>) {
    let (Some(a), b) = (answers(old), answers(new)) else {
        return;
    };
    for (status, answer) in a {
        let Some(other) = b.and_then(|b| b.get(status)) else {
            out.push(Breaking::new(
                format!("{at}: the answer {status} was removed"),
                None,
            ));
            continue;
        };
        let here = format!("{at}: answer {status}");
        compare_content(docs, (answer, other), Side::Response, &here, out);
        let headers = |v: &Value, doc: &Value| {
            resolve(doc, v)
                .get("headers")
                .and_then(Value::as_object)
                .map(|h| h.keys().cloned().collect::<Vec<_>>())
                .unwrap_or_default()
        };
        let now = headers(other, docs.new);
        for h in headers(answer, docs.old)
            .into_iter()
            .filter(|h| !now.contains(h))
        {
            out.push(Breaking::new(
                format!("{here}: the header {h} was removed"),
                None,
            ));
        }
    }
}

/// Does the route need a signed-in caller? (`security` of the route, else of the document; an empty requirement means none.)
fn needs_sign_in(doc: &Value, op: &Value) -> bool {
    match op
        .get("security")
        .or_else(|| doc.get("security"))
        .and_then(Value::as_array)
    {
        Some(list) => {
            !list.is_empty()
                && !list
                    .iter()
                    .any(|r| r.as_object().is_some_and(|o| o.is_empty()))
        }
        None => false,
    }
}

/// What breaks a client of the last release `old`, in the document `new` of this branch.
pub fn breaking(old: &Value, new: &Value) -> Vec<Breaking> {
    let docs = Docs { old, new };
    let (a, b) = (routes(old), routes(new));
    let mut out = vec![];
    for (key, was) in &a {
        let Some(is) = b.get(key) else {
            out.push(Breaking::new(
                format!("removed route {key}"),
                Some(announced(was.op)),
            ));
            continue;
        };
        if needs_sign_in(new, is.op) && !needs_sign_in(old, was.op) {
            out.push(Breaking::new(
                format!("{key}: it now needs a signed-in caller"),
                None,
            ));
        }
        operation_id::compare(old, (was, is), key, &mut out);
        compare_params(docs, (was, is), key, &mut out);
        body::compare(docs, (was, is), key, &mut out);
        compare_answers(docs, (was, is), key, &mut out);
    }
    out
}
