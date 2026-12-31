//! A choice (`oneOf`) in the OpenAPI document holds only when an answer matches exactly one of its branches (review of #829).
//!
//! A standard JSON Schema validator treats an object as open unless it says `additionalProperties: false`, and fails a
//! `oneOf` when more than one branch matches. The project's own answer checker (`headla_testkit::http::conform`) reads
//! objects as closed and a `oneOf` as "any branch", so it cannot see a choice whose branches overlap: a typed client would
//! then reject a documented answer.
//!
//! The closest test is `a_named_answer_holds_its_shape_under_data` in `openapi_answers.rs`, which walks the named answers.
//! It cannot be extended: it checks with the project's closed-object reading, and that file is near the 300-line limit.

use headla_api::ApiDoc;
use serde_json::{json, Value};
use utoipa::OpenApi;

/// The shared schema `name` of the document.
fn shared<'a>(doc: &'a Value, name: &str) -> &'a Value {
    &doc["components"]["schemas"][name]
}

/// Does `value` match `schema` the way a standard JSON Schema validator reads it: objects open unless
/// `additionalProperties` is `false`, `oneOf` met by exactly one branch, `anyOf` by at least one, `allOf` by every part?
fn matches(doc: &Value, schema: &Value, value: &Value) -> bool {
    if let Some(target) = schema["$ref"].as_str() {
        let name = target.trim_start_matches("#/components/schemas/");
        return matches(doc, shared(doc, name), value);
    }
    let parts = |key: &str| schema[key].as_array().cloned().unwrap_or_default();
    let met = |key: &str| {
        parts(key)
            .iter()
            .filter(|part| matches(doc, part, value))
            .count()
    };
    if schema.get("allOf").is_some() && met("allOf") != parts("allOf").len() {
        return false;
    }
    if schema.get("oneOf").is_some() && met("oneOf") != 1 {
        return false;
    }
    if schema.get("anyOf").is_some() && met("anyOf") == 0 {
        return false;
    }
    if let Some(allowed) = schema["enum"].as_array() {
        if !allowed.contains(value) {
            return false;
        }
    }
    typed(schema, value) && fields_match(doc, schema, value)
}

/// Is `value` of the type (or one of the types) `schema` names? A schema without a type takes any value.
fn typed(schema: &Value, value: &Value) -> bool {
    let kinds: Vec<&str> = match &schema["type"] {
        Value::String(one) => vec![one.as_str()],
        Value::Array(many) => many.iter().filter_map(Value::as_str).collect(),
        _ => return true,
    };
    kinds.iter().any(|kind| match *kind {
        "object" => value.is_object(),
        "array" => value.is_array(),
        "string" => value.is_string(),
        "integer" => value.is_i64() || value.is_u64(),
        "number" => value.is_number(),
        "boolean" => value.is_boolean(),
        "null" => value.is_null(),
        _ => false,
    })
}

/// Do the fields of an object `value` meet `schema`: every required field there, each described field matching, and no
/// other field when the schema is closed? Items of a list match `items`. Any other value passes.
fn fields_match(doc: &Value, schema: &Value, value: &Value) -> bool {
    if let Some(items) = value.as_array() {
        return schema
            .get("items")
            .is_none_or(|each| items.iter().all(|item| matches(doc, each, item)));
    }
    let Some(fields) = value.as_object() else {
        return true;
    };
    let described = schema["properties"].as_object();
    let required = schema["required"].as_array().cloned().unwrap_or_default();
    let present = required
        .iter()
        .filter_map(Value::as_str)
        .all(|name| fields.contains_key(name));
    let each_fits =
        fields.iter().all(
            |(name, field)| match described.and_then(|all| all.get(name)) {
                Some(field_schema) => matches(doc, field_schema, field),
                None => schema["additionalProperties"] != json!(false),
            },
        );
    present && each_fits
}

/// How many branches of the shared choice `name` does `value` match?
fn branches_met(doc: &Value, name: &str, value: &Value) -> usize {
    let branches = shared(doc, name)["oneOf"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(!branches.is_empty(), "{name} is no choice in the document");
    branches
        .iter()
        .filter(|branch| matches(doc, branch, value))
        .count()
}

/// The answer of `PATCH /users/me` (and `/users/{id}`) after a change of one's own roles: the full person with `session`,
/// and the answer when reading them again failed: only their id with `session`. Changed with issue #1142: a field the caller may not read is
/// left out of a person, so the second is one shape with the first, which each has to match; a choice of two would match both.
#[test]
fn every_answer_of_a_changed_user_matches_its_one_shape() {
    let doc = serde_json::to_value(ApiDoc::openapi()).unwrap_or_default();
    let tokens = json!({"access_token": "a.b.c", "expires": 900, "refresh_token": "r"});
    let full = json!({
        "id": "u1", "email": "ann@example.com", "first_name": "Ann", "last_name": "Lee",
        "roles": ["r1"], "status": "active", "last_access": null, "session": tokens,
    });
    let ended = json!({
        "id": "u1", "email": "ann@example.com", "first_name": "Ann", "last_name": "Lee",
        "roles": [], "status": "active", "last_access": "2026-12-18T10:00:00Z", "session": "ended",
    });
    let saved = json!({"id": "u1", "session": tokens});
    for answer in [
        &full,
        &ended,
        &saved,
        &json!({"id": "u1", "session": "ended"}),
        // Another person, read back by a caller who may read only the first name.
        &json!({"id": "u2", "first_name": "Ann"}),
    ] {
        assert!(
            matches(&doc, shared(&doc, "ChangedUser"), answer),
            "{answer} must match"
        );
    }
    for wrong in [
        json!({"session": "ended"}),
        json!({"id": "u1", "session": "over"}),
        json!({"id": "u1", "session": null}),
        json!({"id": "u1", "email": null}),
    ] {
        assert!(
            !matches(&doc, shared(&doc, "ChangedUser"), &wrong),
            "{wrong} is no answer"
        );
    }
}

/// The checker itself: an open object accepts extra fields, a closed one does not, and a choice of two branches that both
/// match is refused.
#[test]
fn the_standard_reading_refuses_an_overlapping_choice() {
    let doc = json!({"components": {"schemas": {
        "Open": {"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}}},
        "Closed": {"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}},
                   "additionalProperties": false},
        "Both": {"oneOf": [{"$ref": "#/components/schemas/Open"}, {"$ref": "#/components/schemas/Closed"}]},
    }}});
    let extra = json!({"id": "u1", "email": "ann@example.com"});
    assert!(matches(&doc, shared(&doc, "Open"), &extra));
    assert!(!matches(&doc, shared(&doc, "Closed"), &extra));
    assert_eq!(branches_met(&doc, "Both", &extra), 1);
    assert_eq!(branches_met(&doc, "Both", &json!({"id": "u1"})), 2);
    assert!(!matches(&doc, shared(&doc, "Both"), &json!({"id": "u1"})));
}
