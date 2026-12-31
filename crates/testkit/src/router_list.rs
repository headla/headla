//! Every route of an axum router as `METHOD /path` (issue #1375), read from the router itself, so the access table of the tests is held to
//! what the server answers and not to a list written by hand. axum has no public way to list its routes; its `Debug` text names every
//! path and the methods that have a handler. axum is pinned to one version, and `router_list_tests.rs` fails when that text changes.

use axum::Router;
use std::collections::BTreeMap;

/// The method fields of a method router in its `Debug` text.
const METHODS: [&str; 9] = [
    "get", "head", "delete", "options", "patch", "post", "put", "trace", "connect",
];

/// The method of a path that answers every method (a service, or a method router with a fallback of its own), or whose handler cannot be
/// read. No table has a line for it, so such a path fails the tests instead of leaving the list.
pub const ANY: &str = "ANY";

/// Every route of `router` as `METHOD /path`, sorted.
pub fn routes_of<S>(router: &Router<S>) -> Vec<String> {
    let text = format!("{router:?}");
    let ours = text.split("fallback_router").next().unwrap_or("");
    let (mut paths, mut methods) = (BTreeMap::new(), BTreeMap::new());
    for piece in ours.split("RouteId(").skip(1) {
        let Some((id, rest)) = piece.split_once("): ") else {
            continue;
        };
        match rest.strip_prefix('"').and_then(|r| r.split_once('"')) {
            Some((path, _)) => drop(paths.insert(id, path)),
            None => drop(methods.insert(id, methods_of(rest))),
        }
    }
    let mut out: Vec<String> = paths
        .iter()
        .flat_map(|(id, path)| {
            let named = methods.get(id).cloned().unwrap_or_else(any);
            named.into_iter().map(move |m| format!("{m} {path}"))
        })
        .collect();
    out.sort();
    out
}

fn any() -> Vec<String> {
    vec![ANY.to_string()]
}

/// The methods the `Debug` text of one endpoint has a handler for.
fn methods_of(endpoint: &str) -> Vec<String> {
    let field = |name: &str| {
        let starts = [format!("{{ {name}: "), format!(", {name}: ")];
        let found = starts.iter().find_map(|s| endpoint.split_once(s.as_str()));
        found.map(|(_, value)| value)
    };
    let own_fallback = field("fallback").is_none_or(|v| !v.starts_with("Default"));
    if own_fallback {
        return any();
    }
    METHODS
        .iter()
        .filter(|name| field(name).is_some_and(|v| !v.starts_with("None")))
        .map(|name| name.to_uppercase())
        .collect()
}

#[cfg(test)]
#[path = "router_list_tests.rs"]
mod tests;
