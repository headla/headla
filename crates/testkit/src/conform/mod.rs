//! Does an answer the server sent fit the schema the OpenAPI document describes for it (issue #718)? A small checker for the
//! parts of JSON Schema the document uses: `$ref`, `oneOf`/`anyOf`/`allOf`, `type` (with `nullable` and a list of types),
//! `required`, `properties`, `additionalProperties`, `items` and `enum`. It names every place that does not fit, so a test
//! shows them all at once.
//!
//! The document describes shapes the server serialises from its own types, so an object that lists `properties` is closed
//! unless it says `additionalProperties: true`: a member it does not describe is a drift (a renamed field whose old name is
//! optional would pass otherwise). An object put together with `allOf` is closed over the members of all its parts.
//!
//! `route.rs` finds the route of a request in the document and checks a whole answer against it; `documented.rs` is the one
//! check every test crate's request helper runs with it.

mod documented;
mod route;
#[cfg(test)]
#[path = "conform_tests.rs"]
mod tests;

pub use documented::Documented;
pub use route::{answer_misfits, route};
use serde_json::Value;

/// How deep `$ref`s are followed before the checker gives up (the document has no cycles this deep).
const DEPTH: usize = 24;

/// The schema a `$ref` points at, in `doc` (the schema itself when it is no reference).
fn resolve<'a>(doc: &'a Value, schema: &'a Value) -> &'a Value {
    let mut at = schema;
    for _ in 0..DEPTH {
        let pointer = at["$ref"].as_str().and_then(|r| r.strip_prefix('#'));
        match pointer.and_then(|p| doc.pointer(p)) {
            Some(next) => at = next,
            None => return at,
        }
    }
    at
}

/// The JSON type of a value, as JSON Schema names it.
fn kind(v: &Value) -> &'static str {
    match v {
        Value::Null => "null",
        Value::Bool(_) => "boolean",
        Value::Number(n) if n.is_i64() || n.is_u64() => "integer",
        Value::Number(_) => "number",
        Value::String(_) => "string",
        Value::Array(_) => "array",
        Value::Object(_) => "object",
    }
}

/// Does the value's type fit the schema's `type` (an integer is a number; `nullable` allows null)?
fn type_fits(schema: &Value, v: &Value) -> bool {
    let allowed: Vec<&str> = match &schema["type"] {
        Value::String(t) => vec![t.as_str()],
        Value::Array(all) => all.iter().filter_map(Value::as_str).collect(),
        _ => return true,
    };
    let k = kind(v);
    let nullable = schema["nullable"] == Value::Bool(true);
    allowed.contains(&k)
        || (k == "integer" && allowed.contains(&"number"))
        || (k == "null" && nullable)
}

/// The places where `v` does not fit `schema`, each as `at: why`.
pub fn misfits(doc: &Value, schema: &Value, v: &Value, at: &str) -> Vec<String> {
    walk(doc, schema, v, at, 0)
}

/// The members an object schema names: its `properties` and those of its `allOf` parts (None when it names none).
fn named<'a>(doc: &'a Value, schema: &'a Value, depth: usize) -> Option<Vec<&'a str>> {
    let schema = resolve(doc, schema);
    let own = schema["properties"]
        .as_object()
        .map(|p| p.keys().map(String::as_str).collect());
    let parts = schema["allOf"].as_array().into_iter().flatten();
    let mut all: Option<Vec<&str>> = own;
    for part in parts.filter(|_| depth < DEPTH) {
        if let Some(more) = named(doc, part, depth + 1) {
            all.get_or_insert_with(Vec::new).extend(more);
        }
    }
    all
}

/// The misfits among the members of an object that `schema` does not name: each is walked against `additionalProperties`
/// when that is a schema, allowed when it is `true`, and named as a drift otherwise (when the schema names members).
fn unnamed(doc: &Value, schema: &Value, v: &Value, at: &str, depth: usize) -> Vec<String> {
    let Value::Object(map) = v else { return vec![] };
    let extra = &schema["additionalProperties"];
    let known = named(doc, schema, depth).unwrap_or_default();
    let others = map.iter().filter(|(k, _)| !known.contains(&k.as_str()));
    match extra {
        Value::Bool(true) => vec![],
        Value::Object(_) => others
            .flat_map(|(k, inner)| walk(doc, extra, inner, &format!("{at}.{k}"), depth + 1))
            .collect(),
        _ if known.is_empty() => vec![],
        _ => others
            .map(|(k, _)| format!("{at}.{k}: is not in the document"))
            .collect(),
    }
}

fn walk(doc: &Value, schema: &Value, v: &Value, at: &str, depth: usize) -> Vec<String> {
    let mut out = shaped(doc, schema, v, at, depth);
    out.extend(unnamed(doc, resolve(doc, schema), v, at, depth));
    out
}

/// The misfits of `v` against `schema` apart from the members it does not name; an `allOf` part is checked this way, since
/// the members of the other parts are not its own.
fn shaped(doc: &Value, schema: &Value, v: &Value, at: &str, depth: usize) -> Vec<String> {
    let schema = resolve(doc, schema);
    if depth > DEPTH {
        return vec![];
    }
    for key in ["oneOf", "anyOf"] {
        if let Some(forms) = schema[key].as_array() {
            let fits = forms
                .iter()
                .any(|f| walk(doc, f, v, at, depth + 1).is_empty());
            return if fits {
                vec![]
            } else {
                vec![format!("{at}: fits none of its {key} forms")]
            };
        }
    }
    let mut out: Vec<String> = schema["allOf"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|part| shaped(doc, part, v, at, depth + 1))
        .collect();
    if !type_fits(schema, v) {
        out.push(format!(
            "{at}: is {}, the document says {}",
            kind(v),
            schema["type"]
        ));
        return out;
    }
    if let Some(values) = schema["enum"].as_array() {
        if !values.contains(v) {
            out.push(format!("{at}: {v} is not one of {}", schema["enum"]));
        }
    }
    out.extend(members(doc, schema, v, at, depth));
    out
}

/// The misfits inside an object (required and described members) or an array (its entries).
fn members(doc: &Value, schema: &Value, v: &Value, at: &str, depth: usize) -> Vec<String> {
    let mut out = vec![];
    if let Value::Object(map) = v {
        for name in schema["required"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
        {
            if !map.contains_key(name) {
                out.push(format!("{at}.{name}: is missing"));
            }
        }
        for (name, prop) in schema["properties"].as_object().into_iter().flatten() {
            if let Some(inner) = map.get(name) {
                out.extend(walk(doc, prop, inner, &format!("{at}.{name}"), depth + 1));
            }
        }
    }
    if let (Value::Array(list), Some(entry)) = (v, schema.get("items")) {
        for (i, inner) in list.iter().enumerate() {
            out.extend(walk(doc, entry, inner, &format!("{at}[{i}]"), depth + 1));
        }
    }
    out
}

/// The schema `doc` describes for the `status` answer of `method path` (JSON), or null when it describes none.
pub fn answer_schema<'a>(doc: &'a Value, method: &str, path: &str, status: u16) -> &'a Value {
    let answer = &doc["paths"][path][method.to_lowercase()]["responses"][status.to_string()];
    &answer["content"]["application/json"]["schema"]
}
