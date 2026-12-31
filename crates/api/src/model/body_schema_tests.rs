//! The bodies the OpenAPI document describes for the model routes are the bodies their handlers accept (issue #562): a body
//! built from the document's schema (the required members, each with the smallest value its schema allows) is parsed without
//! a problem, and the same body without a required member is refused. A fuzzer that builds its input from the document then
//! reaches the handler instead of a 400.
//!
//! The bodies of a new collection and a new field are described too (issue #724); their changes are held in `body_change_tests`.
//!
//! Closest tests: the tests of `order_dto`, `index_dto`, `rename_dto` and `relation_dto`, which hold each parser to hand-written bodies; these
//! hold the parsers to the document, so they need the document and live beside the module that owns all four.

use super::dto::{
    collection_order, conversion_request, field_order, index_fields, relation_request,
};
use super::dto::{field_from_json, new_collection};
// `POST /model/import` (issue #459) is one more row of the same table.
use super::rename_dto::rename_request;
use crate::http::openapi::ApiDoc;
use serde_json::{json, Map, Value};
use utoipa::OpenApi;

/// `schema`, with a `$ref` to a component of `doc` resolved; of a choice that may be null (`oneOf`), the choice that is not.
pub(super) fn resolved<'a>(doc: &'a Value, schema: &'a Value) -> &'a Value {
    let mut choices = schema["oneOf"].as_array().into_iter().flatten();
    if let Some(not_null) = choices.find(|c| c["type"] != "null") {
        return resolved(doc, not_null);
    }
    match schema["$ref"].as_str().and_then(|r| r.rsplit('/').next()) {
        Some(name) => &doc["components"]["schemas"][name],
        None => schema,
    }
}

/// The smallest value `schema` allows: an object of its required members, a list of `minItems` entries, a text of letters.
pub(super) fn example(doc: &Value, schema: &Value) -> Value {
    let schema = resolved(doc, schema);
    if let Some(first) = schema["enum"].get(0) {
        return first.clone();
    }
    // A member that may be null has a list of types (`["integer", "null"]`): the first that is not null.
    let types = schema["type"].as_array().cloned().unwrap_or_default();
    let listed = types
        .iter()
        .filter_map(Value::as_str)
        .find(|t| *t != "null");
    match schema["type"].as_str().or(listed) {
        Some("object") => {
            let required = schema["required"].as_array().into_iter().flatten();
            let members = required
                .filter_map(Value::as_str)
                .map(|name| (name.to_string(), example(doc, &schema["properties"][name])));
            Value::Object(members.collect::<Map<_, _>>())
        }
        Some("array") => {
            let n = schema["minItems"].as_u64().unwrap_or(1);
            Value::Array((0..n).map(|_| example(doc, &schema["items"])).collect())
        }
        Some("integer") => Value::from(schema["minimum"].as_i64().unwrap_or(0).max(0)),
        Some("boolean") => Value::Bool(true),
        _ => Value::String("title".into()),
    }
}

/// The JSON body schema of `method path`.
pub(super) fn body_of(doc: &Value, method: &str, path: &str) -> Value {
    doc["paths"][path][method]["requestBody"]["content"]["application/json"]["schema"].clone()
}

#[test]
fn a_body_built_from_the_document_is_accepted_and_one_without_a_required_member_is_not() {
    let doc = serde_json::to_value(ApiDoc::openapi()).unwrap_or_default();
    type Parse = fn(&Value) -> bool;
    let routes: [(&str, &str, Parse); 10] = [
        ("post", "/model/import", |b| {
            super::import_dto::export_collections(b).is_ok()
        }),
        ("put", "/fields/{collection}", |b| field_order(b).is_ok()),
        ("put", "/collections", |b| collection_order(b).is_ok()),
        ("post", "/fields/{collection}", |b| {
            field_from_json(b).is_ok()
        }),
        // An empty name is refused when the collection is checked, before anything is made.
        ("post", "/collections", |b| {
            new_collection(b).is_ok_and(|c| !c.name.is_empty())
        }),
        ("post", "/indexes/{collection}", |b| {
            index_fields(b).is_ok_and(|f| f.len() >= 2)
        }),
        ("post", "/collections/{collection}/rename", |b| {
            rename_request(b).is_ok()
        }),
        ("post", "/fields/{collection}/{field}/rename", |b| {
            rename_request(b).is_ok()
        }),
        ("post", "/relations", |b| relation_request(b).is_ok()),
        ("post", "/relations/convert", |b| {
            conversion_request(b).is_ok()
        }),
    ];
    for (method, path, parses) in routes {
        let schema = body_of(&doc, method, path);
        let body = example(&doc, &schema);
        assert!(parses(&body), "{method} {path}: {body} is refused");
        let required = resolved(&doc, &schema)["required"].clone();
        let names = required.as_array().cloned().unwrap_or_default();
        assert!(
            !names.is_empty(),
            "{method} {path} names no required member"
        );
        for name in names.iter().filter_map(Value::as_str) {
            let mut without = body.clone();
            without.as_object_mut().map(|o| o.remove(name));
            assert!(!parses(&without), "{method} {path}: {without} is accepted");
        }
    }
    every_listed_word_is_taken(&doc);
}

/// The words `member` of the body of `method path` may be (its `enum`); `part` names the object the member is in.
fn listed<'a>(
    doc: &'a Value,
    (method, path): (&str, &str),
    part: &str,
    member: &str,
) -> Vec<&'a str> {
    let mut of = resolved(
        doc,
        &doc["paths"][path][method]["requestBody"]["content"]["application/json"]["schema"],
    );
    if !part.is_empty() {
        of = resolved(doc, &of["properties"][part]);
    }
    let words = resolved(doc, &of["properties"][member])["enum"].as_array();
    words
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect()
}

/// The field types and ID types are listed from their registries (issue #820), so a body built from the document never gets
/// "Unknown field type" or a refused ID type.
fn every_listed_word_is_taken(doc: &Value) {
    let types = listed(doc, ("post", "/fields/{collection}"), "", "type");
    assert!(
        types.contains(&"string") && types.contains(&"m2o"),
        "{types:?}"
    );
    assert_eq!(types.len(), headla_core::model::types::shared().all().len());
    for t in &types {
        let made = field_from_json(&json!({"field": "title", "type": t}));
        let refused = made.err().map(|e| e.to_string()).unwrap_or_default();
        assert!(!refused.contains("Unknown field type"), "{t}: {refused}");
    }
    // Another word is refused, and the refusal repeats at most 64 characters of it (issue #1705).
    let long = json!({"field": "title", "type": "k".repeat(1_000_000)});
    let refused = field_from_json(&long).err().map(|e| e.to_string());
    let told = format!("Unknown field type \"{}…\".", "k".repeat(64));
    assert!(refused == Some(told), "not the short refusal");
    let control = json!({"field": "title", "meta": {"control": "nope"}});
    let refused = field_from_json(&control).err().map(|e| e.to_string());
    assert_eq!(refused.as_deref(), Some("There is no control \"nope\"."));
    for route in [
        ("post", "/collections"),
        ("patch", "/collections/{collection}"),
    ] {
        let ids = listed(doc, route, "meta", "id_type");
        assert_eq!(ids, ["number", "uuid4", "uuid7", "text"], "{route:?}");
        let default = headla_core::model::id_types::DEFAULT;
        assert!(ids
            .iter()
            .all(|i| headla_core::model::id_types::chosen(i, default).is_ok()));
    }
}

#[test]
fn the_example_follows_required_members_list_sizes_and_references() {
    let doc = serde_json::json!({"components": {"schemas": {"Order": {"type": "object", "required": ["fields"],
        "properties": {"fields": {"type": "array", "minItems": 2, "items": {"type": "string"}}, "skip": {"type": "string"}}}}}});
    let body = example(
        &doc,
        &serde_json::json!({"$ref": "#/components/schemas/Order"}),
    );
    assert_eq!(body, serde_json::json!({"fields": ["title", "title"]}));
    let nullable = serde_json::json!({"type": ["integer", "null"], "minimum": 3});
    assert_eq!(example(&doc, &nullable), serde_json::json!(3));
    let order_or_null =
        serde_json::json!({"oneOf": [{"type": "null"}, {"$ref": "#/components/schemas/Order"}]});
    assert_eq!(example(&doc, &order_or_null), body);
}
