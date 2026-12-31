//! The `operationId` of every operation (issues #1531 and #1564): client generators name their methods after it, so each one is unique, and
//! the action at its end says what the route really does. The rule is in `src/http/openapi/operation_id.rs`; its unit test holds it to
//! written examples, and these tests hold the whole document to it.
//!
//! The closest test is `the_document_describes_the_public_routes` in `openapi_golden.rs`, which cannot be extended: it is at the 50-line limit
//! of a function, and that file is near the 300-line limit.

use headla_api::ApiDoc;
use serde_json::Value;
use std::collections::BTreeMap;
use utoipa::OpenApi;

/// The `GET` routes whose `data` holds a project's own fields, so the document gives it no type: each answers one thing. A new route with
/// an untyped `data` is refused until it stands here or names its list (`ItemList`).
const ONE_UNTYPED: [&str; 6] = [
    "/files/{id}",
    "/files/{id}/draft",
    "/files/{id}/revisions/{version}",
    "/items/{collection}/{id}",
    "/items/{collection}/{id}/draft",
    "/items/{collection}/{id}/revisions/{version}",
];

/// The `POST` routes that make many things and have no `GET` that lists them: recovery codes are shown once.
const MADE_UNLISTED: [&str; 1] = ["/auth/2fa/codes"];

fn document() -> Value {
    serde_json::to_value(ApiDoc::openapi()).unwrap_or_default()
}

/// Every operation of the document as (method, path, operation).
fn operations(doc: &Value) -> Vec<(&str, &str, &Value)> {
    let mut all = vec![];
    for (path, item) in doc["paths"].as_object().into_iter().flatten() {
        let ops = item.as_object().into_iter().flatten();
        for (method, op) in ops.filter(|(_, op)| op["responses"].is_object()) {
            all.push((method.as_str(), path.as_str(), op));
        }
    }
    all
}

fn id(op: &Value) -> &str {
    op["operationId"].as_str().unwrap_or_default()
}

/// The schema itself, or the shared one it refers to.
fn resolved<'a>(doc: &'a Value, schema: &'a Value) -> &'a Value {
    let target = schema["$ref"].as_str().and_then(|r| r.strip_prefix('#'));
    target.and_then(|t| doc.pointer(t)).unwrap_or(schema)
}

/// The `data` of the 200 answer of `op`; null when the answer has none (a file, a health report).
fn data<'a>(doc: &'a Value, op: &'a Value) -> &'a Value {
    let answer = &op["responses"]["200"]["content"]["application/json"]["schema"];
    resolved(doc, &resolved(doc, answer)["properties"]["data"])
}

/// Is `data` a list, or a list in one of its forms (a collection that holds one item answers that item)?
fn is_list(doc: &Value, data: &Value) -> bool {
    let forms = data["oneOf"].as_array().into_iter().flatten();
    data["type"] == "array"
        || forms
            .into_iter()
            .any(|f| resolved(doc, f)["type"] == "array")
}

#[test]
fn no_operation_id_stands_twice() {
    let doc = document();
    let mut routes: BTreeMap<&str, Vec<String>> = BTreeMap::new();
    for (method, path, op) in operations(&doc) {
        let route = format!("{} {path}", method.to_uppercase());
        routes.entry(id(op)).or_default().push(route);
    }
    assert!(routes.contains_key("roles_list"), "{routes:?}");
    assert!(!routes.contains_key(""), "a route has no ID: {routes:?}");
    routes.retain(|_, named| named.len() > 1);
    assert_eq!(routes, BTreeMap::new());
}

/// Closest test: `no_operation_id_stands_twice` above, which compares the IDs with each other and never with the answers.
#[test]
fn a_get_is_named_list_exactly_when_it_answers_a_list() {
    let doc = document();
    let (mut wrong, mut untyped) = (vec![], vec![]);
    let mut lists = 0;
    for (_, path, op) in operations(&doc).into_iter().filter(|o| o.0 == "get") {
        let data = data(&doc, op);
        let expected = if is_list(&doc, data) {
            "_list"
        } else {
            "_read"
        };
        lists += usize::from(expected == "_list");
        if !id(op).ends_with(expected) {
            wrong.push(format!("GET {path}: {} is not {expected}", id(op)));
        }
        let typed = ["type", "oneOf", "allOf", "properties"];
        if data.is_object() && typed.iter().all(|k| data.get(k).is_none()) {
            untyped.push(path);
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
    assert_eq!(untyped, ONE_UNTYPED);
    assert!(lists >= 25, "only {lists} lists");
}

/// Closest test: `a_get_is_named_list_exactly_when_it_answers_a_list` above, which reads the answer; what a `POST` does is not in its answer,
/// so this one looks at the `GET` beside it.
#[test]
fn a_post_is_named_create_where_a_get_lists_what_it_makes() {
    let doc = document();
    let mut wrong = vec![];
    for (_, path, op) in operations(&doc).into_iter().filter(|o| o.0 == "post") {
        let words = path
            .split('/')
            .filter(|s| !s.is_empty() && !s.contains('{'));
        let listed = is_list(&doc, data(&doc, &doc["paths"][path]["get"]));
        let creates = listed || words.count() == 1 || MADE_UNLISTED.contains(&path);
        if id(op).ends_with("_create") != creates {
            wrong.push(format!("POST {path}: {}", id(op)));
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
}
