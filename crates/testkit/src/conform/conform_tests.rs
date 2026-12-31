//! The checker's own tests: a planted misfit is named, and the route lookup and the answer check of `route.rs` work.

use super::misfits;
use super::route::{answer_misfits, route};
use super::Documented;
use serde_json::{json, Value};

/// A document with a literal route beside a named one, and one answer described.
fn doc() -> Value {
    let user =
        json!({"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}}});
    let ok = json!({"200": {"content": {"application/json": {"schema": user}}}});
    json!({"paths": {
        "/users/{id}": {"get": {"responses": ok}},
        "/users/me": {"get": {"responses": ok}},
        "/users/{id}/sessions": {"get": {"responses": {"204": {}}}},
    }})
}

#[test]
fn a_uri_is_the_route_with_the_most_fixed_parts() {
    let doc = doc();
    assert_eq!(route(&doc, "GET", "/users/me?fields=id"), Some("/users/me"));
    assert_eq!(route(&doc, "GET", "/users/7"), Some("/users/{id}"));
    assert_eq!(
        route(&doc, "GET", "/users/7/sessions"),
        Some("/users/{id}/sessions")
    );
    // A trailing slash is the same route (the router serves it), never a template whose last named part is empty (#829).
    assert_eq!(route(&doc, "GET", "/users/7/?a=1"), Some("/users/{id}"));
    assert_eq!(route(&doc, "GET", "/users//sessions"), None);
    assert_eq!(route(&doc, "GET", "/users"), None);
    assert_eq!(route(&doc, "GET", "/users/7/sessions/2"), None);
}

/// Review of #718 (#829): a literal template that lacks the request's method is not its route; the less specific template that
/// has the method is, so its answer is checked against the right description.
#[test]
fn a_uri_is_the_route_that_has_its_method() {
    let user =
        json!({"type": "object", "required": ["id"], "properties": {"id": {"type": "string"}}});
    let ok = json!({"200": {"content": {"application/json": {"schema": user}}}});
    let doc = json!({"paths": {
        "/users/{id}": {"patch": {"responses": ok}},
        "/users/me": {"get": {"responses": ok}},
    }});
    assert_eq!(route(&doc, "PATCH", "/users/me"), Some("/users/{id}"));
    assert_eq!(route(&doc, "GET", "/users/me"), Some("/users/me"));
    assert_eq!(route(&doc, "DELETE", "/users/me"), None);
    assert!(answer_misfits(&doc, "PATCH", "/users/me", 200, &json!({"id": "7"})).is_empty());
    assert_eq!(
        answer_misfits(&doc, "PATCH", "/users/me", 200, &json!({})),
        ["PATCH /users/me.id: is missing"]
    );
    // Second review of #829: an answer to a method no template of the path describes (a handler missing from the
    // document) is a drift, not a pass.
    assert_eq!(
        answer_misfits(&doc, "DELETE", "/users/me", 200, &json!({})),
        ["DELETE /users/me: the document describes no DELETE route for /users/me"]
    );
    assert_eq!(
        answer_misfits(&doc, "DELETE", "/users/me?x=1", 204, &Value::Null),
        ["DELETE /users/me?x=1: the document describes no DELETE route for /users/me?x=1"]
    );
}

#[test]
fn an_answer_is_checked_against_its_route_and_status() {
    let doc = doc();
    let fits = json!({"id": "7"});
    assert!(answer_misfits(&doc, "GET", "/users/7", 200, &fits).is_empty());
    assert_eq!(
        answer_misfits(&doc, "GET", "/users/7", 200, &json!({"id": 7})),
        ["GET /users/7.id: is integer, the document says \"string\""]
    );
    // A status the route does not describe is a drift too; a route the document does not name is not checked here.
    assert_eq!(
        answer_misfits(&doc, "GET", "/users/7", 201, &fits),
        ["GET /users/7: answers 201, which the document does not describe"]
    );
    assert!(answer_misfits(&doc, "GET", "/files/7", 200, &fits).is_empty());
    // An answer described with no JSON body (204) has nothing to check.
    assert!(answer_misfits(&doc, "GET", "/users/7/sessions", 204, &Value::Null).is_empty());
}

/// The document `Documented` checks against in the tests below.
fn users_doc() -> Value {
    doc()
}

static USERS: Documented = Documented::new(users_doc);

/// Review of #718 (#829): the one check every crate's request helper runs. A JSON success answer that fits passes, one that
/// does not fails the test; an error answer and a body that is not JSON are not checked.
#[test]
fn the_shared_check_passes_a_fitting_answer_and_skips_what_it_does_not_check() {
    let fits = json!({"id": "7"});
    USERS.check("GET", "/users/7", (200, "application/json"), &fits);
    USERS.check(
        "GET",
        "/users/7",
        (404, "application/problem+json"),
        &json!({}),
    );
    USERS.check("GET", "/users/7", (200, "text/csv"), &Value::Null);
    assert!(USERS.doc()["paths"]["/users/me"]["get"].is_object());
}

#[test]
#[should_panic(expected = "GET /users/7.id: is integer")]
fn the_shared_check_fails_an_answer_that_does_not_fit() {
    USERS.check(
        "GET",
        "/users/7",
        (200, "application/json"),
        &json!({"id": 7}),
    );
}

#[test]
fn a_planted_misfit_is_named_and_a_fitting_answer_is_not() {
    let doc = json!({"components": {"schemas": {"Role": {"type": "object", "required": ["id", "name"],
        "properties": {"id": {"type": "string"}, "name": {"type": "string"}, "users": {"type": "integer"},
        "kind": {"type": "string", "enum": ["a", "b"]}, "note": {"type": "string", "nullable": true},
        "size": {"type": "number"}}}}}});
    let schema = json!({"type": "object", "required": ["data"],
        "properties": {"data": {"type": "array", "items": {"$ref": "#/components/schemas/Role"}}}});
    let good = json!({"data": [{"id": "1", "name": "A", "users": 2, "kind": "a", "note": null, "size": 3}]});
    assert_eq!(misfits(&doc, &schema, &good, "body"), Vec::<String>::new());
    // A member the shape does not describe is a drift (a renamed field whose old name is optional in the document).
    let renamed = json!({"data": [{"id": "1", "name": "A", "user_count": 2}]});
    assert_eq!(
        misfits(&doc, &schema, &renamed, "body"),
        ["body.data[0].user_count: is not in the document"]
    );
    let bad = json!({"data": [{"id": 1, "users": "two", "kind": "c", "note": 4}]});
    assert_eq!(
        misfits(&doc, &schema, &bad, "body"),
        [
            "body.data[0].name: is missing",
            "body.data[0].id: is integer, the document says \"string\"",
            "body.data[0].users: is string, the document says \"integer\"",
            "body.data[0].kind: \"c\" is not one of [\"a\",\"b\"]",
            "body.data[0].note: is integer, the document says \"string\"",
        ]
    );
    assert_eq!(
        misfits(&doc, &schema, &json!({}), "b"),
        ["b.data: is missing"]
    );
}

#[test]
fn a_value_fits_one_of_its_forms_or_is_named() {
    let doc = json!({});
    let either =
        json!({"oneOf": [{"type": "string"}, {"type": "array", "items": {"type": "integer"}}]});
    assert!(misfits(&doc, &either, &json!("sql"), "d").is_empty());
    assert!(misfits(&doc, &either, &json!([1, 2]), "d").is_empty());
    assert_eq!(
        misfits(&doc, &either, &json!(true), "d"),
        ["d: fits none of its oneOf forms"]
    );
    let both = json!({"allOf": [{"required": ["a"]}, {"required": ["b"]}]});
    assert_eq!(
        misfits(&doc, &both, &json!({"a": 1}), "d"),
        ["d.b: is missing"]
    );
    let types = json!({"type": ["string", "null"]});
    assert!(misfits(&doc, &types, &Value::Null, "d").is_empty());
}

#[test]
fn a_map_checks_each_value_and_parts_of_a_whole_see_all_its_members() {
    let doc = json!({"components": {"schemas": {"User": {"type": "object", "required": ["id"],
        "properties": {"id": {"type": "string"}}}}}});
    let counts =
        json!({"type": "object", "additionalProperties": {"type": "integer", "minimum": 0}});
    assert!(misfits(&doc, &counts, &json!({"login_failed": 2}), "c").is_empty());
    assert_eq!(
        misfits(&doc, &counts, &json!({"login_failed": "two"}), "c"),
        ["c.login_failed: is string, the document says \"integer\""]
    );
    let open = json!({"type": "object", "properties": {"a": {}}, "additionalProperties": true});
    assert!(misfits(&doc, &open, &json!({"a": 1, "b": 2}), "o").is_empty());
    let changed = json!({"allOf": [{"$ref": "#/components/schemas/User"},
        {"type": "object", "properties": {"session": {"type": "object"}}}]});
    assert!(misfits(&doc, &changed, &json!({"id": "1", "session": {}}), "u").is_empty());
    assert_eq!(
        misfits(&doc, &changed, &json!({"id": "1", "sessions": {}}), "u"),
        ["u.sessions: is not in the document"]
    );
}
