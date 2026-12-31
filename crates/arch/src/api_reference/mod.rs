//! The API reference: `docs/reference/api.md` and one page for each part of the API, written from the OpenAPI document of the
//! code (`crates/api/tests/openapi.golden.json`, which a release copies to `release/openapi.json`) and the example requests in
//! `crates/arch/api-examples/<part>.json`. [`pages`] writes them and [`problems`] names what the document or the examples lack:
//! a route without a page, a body without an example, an example of no route. A test compares the checked-in pages with these texts.

mod example;
mod index;
mod part;
mod route;
mod shapes;
mod words;

pub use part::{Part, PARTS};

use route::{routes, Route, METHODS};
use serde_json::{Map, Value};
use std::fs;
use std::path::Path;

/// The command that writes the pages again.
const BLESS: &str = "cargo test -p headla-arch --test api_reference -- --ignored bless";

/// One page of the reference: its path in the repository and its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Page {
    pub path: String,
    pub text: String,
}

/// The examples of every part, by `METHOD /path`. A file that is missing or is not a JSON object is an error that names it.
pub fn read_examples(folder: &Path) -> Result<Value, String> {
    let mut all = Map::new();
    for part in &PARTS {
        let file = folder.join(format!("{}.json", part.id));
        let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let read: Map<String, Value> =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
        all.extend(read);
    }
    Ok(Value::Object(all))
}

/// Every page: the index first, then one for each part.
pub fn pages(doc: &Value, examples: &Value) -> Vec<Page> {
    let all = routes(doc);
    let mut out = vec![Page {
        path: "docs/reference/api.md".into(),
        text: index::page(doc, &all),
    }];
    out.extend(PARTS.iter().map(|part| Page {
        path: format!("docs/reference/{}", part.file()),
        text: part::page(doc, part, &all, examples),
    }));
    out
}

/// What keeps the reference from being whole, one line each.
pub fn problems(doc: &Value, examples: &Value) -> Vec<String> {
    let all = routes(doc);
    let mut out: Vec<String> = all.iter().flat_map(|r| lacks(r, examples)).collect();
    for (path, item) in doc["paths"].as_object().into_iter().flatten() {
        let methods = item.as_object().into_iter().flatten().map(|(m, _)| m);
        for method in methods.filter(|m| !METHODS.contains(&m.as_str())) {
            out.push(format!("{path}: the reference does not know `{method}`"));
        }
    }
    for key in examples.as_object().into_iter().flatten().map(|(k, _)| k) {
        if !all.iter().any(|r| r.key() == *key) {
            out.push(format!("{key}: an example of a route that is not there"));
        }
    }
    out
}

/// What one route lacks: a part that holds its tag, an example of its body, a value for a parameter of its path.
fn lacks(route: &Route, examples: &Value) -> Vec<String> {
    let key = route.key();
    let own = &examples[&key];
    let mut out = vec![];
    if !PARTS.iter().any(|p| p.holds(route)) {
        out.push(format!("{key}: no part of the reference holds its tag"));
    }
    let given = ["body", "form", "file"].iter().any(|k| !own[k].is_null());
    if route.op["requestBody"].is_object() && !given {
        out.push(format!("{key}: its body has no example"));
    }
    if example::filled_path(route, own).contains('{') {
        out.push(format!("{key}: a parameter of its path has no example"));
    }
    out
}

#[cfg(test)]
#[path = "api_reference_tests.rs"]
mod tests;
