//! The `operationId` of a route the last release had (issue #1560): generated clients name their methods after it, so another ID,
//! or none, renames a method and breaks them.
//!
//! Before issue #1531 the ID was the name of the handler, and `list` or `read` stood at many routes. Such a document promised no
//! names, so nothing is compared with it. Every later one gives each operation an ID of its own
//! (`crates/api/tests/openapi_operation_ids.rs`), so the check starts by itself with the first release made after that issue.

use super::{routes, Route};
use crate::compat::policy::Breaking;
use serde_json::Value;
use std::collections::BTreeSet;

fn id<'a>(route: &Route<'a>) -> Option<&'a str> {
    route.op.get("operationId").and_then(Value::as_str)
}

/// Does each ID of the document stand at one operation only?
fn names_operations(doc: &Value) -> bool {
    let mut seen = BTreeSet::new();
    routes(doc)
        .values()
        .filter_map(id)
        .all(|name| seen.insert(name))
}

/// What breaks between the ID of `was` in the `release` and the ID of `is` in this branch.
pub(super) fn compare(
    release: &Value,
    (was, is): (&Route, &Route),
    at: &str,
    out: &mut Vec<Breaking>,
) {
    let (Some(old), new) = (id(was), id(is)) else {
        return;
    };
    if new == Some(old) || !names_operations(release) {
        return;
    }
    let what = match new {
        Some(new) => format!("{at}: the operationId changed from {old} to {new}"),
        None => format!("{at}: the operationId {old} was removed"),
    };
    out.push(Breaking::new(what, None));
}
