//! Which route of the OpenAPI document a request is, and whether the answer it got fits what the document describes for
//! that route and status (issue #718). The shared request helper of the HTTP tests runs every success answer through
//! [`answer_misfits`], so each answer a test reads is checked against its described shape in one place.

use super::{answer_schema, misfits};
use serde_json::Value;

/// The path of `uri` without its query and without a trailing slash (`/items/a/` is `/items/a`).
fn path_of(uri: &str) -> &str {
    let path = uri.split(['?', '#']).next().unwrap_or(uri);
    match path.strip_suffix('/') {
        Some(p) if !p.is_empty() => p,
        _ => path,
    }
}

/// How many fixed parts the route template `route` shares with the path parts `parts`, or None when it is another route.
fn fixed_parts(route: &str, parts: &[&str]) -> Option<usize> {
    let pieces: Vec<&str> = route.split('/').collect();
    if pieces.len() != parts.len() {
        return None;
    }
    let mut fixed = 0;
    for (piece, part) in pieces.iter().zip(parts) {
        let named = piece.starts_with('{') && piece.ends_with('}');
        if (!named && piece != part) || (named && part.is_empty()) {
            return None;
        }
        fixed += usize::from(!named);
    }
    Some(fixed)
}

/// The templates of `doc` that match the path of `uri`, each with its item and its number of fixed parts.
fn templates<'a>(doc: &'a Value, uri: &str) -> Vec<(usize, &'a str, &'a Value)> {
    let parts: Vec<&str> = path_of(uri).split('/').collect();
    let Some(routes) = doc["paths"].as_object() else {
        return vec![];
    };
    routes
        .iter()
        .filter_map(|(r, item)| fixed_parts(r, &parts).map(|n| (n, r.as_str(), item)))
        .collect()
}

/// The route `doc` names for `method uri`: of the templates that match and describe `method`, the one with the most fixed
/// parts (`/users/me` wins over `/users/{id}` when both have the method). None when the document names no route for it.
pub fn route<'a>(doc: &'a Value, method: &str, uri: &str) -> Option<&'a str> {
    let method = method.to_lowercase();
    templates(doc, uri)
        .into_iter()
        .filter(|(_, _, item)| item.get(&method).is_some())
        .max_by_key(|(n, _, _)| *n)
        .map(|(_, r, _)| r)
}

/// The places where the `status` answer `body` of `method uri` does not fit what `doc` describes. A status the route does
/// not describe, and a method no template of a named path describes, are named; a path the document does not name, and an
/// answer described without a JSON body, give none.
pub fn answer_misfits(
    doc: &Value,
    method: &str,
    uri: &str,
    status: u16,
    body: &Value,
) -> Vec<String> {
    let at = format!("{method} {uri}");
    let Some(path) = route(doc, method, uri) else {
        // A path the document names, answered to a method none of its templates describes (a handler missing from the
        // document), is a drift; a path it does not name at all is not checked here (second review of #829).
        if templates(doc, uri).is_empty() {
            return vec![];
        }
        return vec![format!(
            "{at}: the document describes no {method} route for {uri}"
        )];
    };
    let responses = &doc["paths"][path][method.to_lowercase()]["responses"];
    if responses[status.to_string()].is_null() {
        return vec![format!(
            "{at}: answers {status}, which the document does not describe"
        )];
    }
    let schema = answer_schema(doc, method, path, status);
    if schema.is_null() {
        return vec![];
    }
    misfits(doc, schema, body, &at)
}
