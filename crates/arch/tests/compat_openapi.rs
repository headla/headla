//! The API compatibility gate (issue #241) on planted documents: what only adds passes, what removes, renames or narrows fails.

use headla_arch::compat::openapi::breaking;
use serde_json::{json, Value};

/// A document with one route `GET /things/{id}` that answers `200` with the schema `answer`, takes `parameters` and `body`.
fn doc(parameters: Value, body: Value, answer: Value) -> Value {
    let mut op = json!({
        "parameters": parameters,
        "responses": {"200": {"description": "ok", "content": {"application/json": {"schema": answer}}}}
    });
    if !body.is_null() {
        op["requestBody"] = body;
    }
    json!({"openapi": "3.1.0", "paths": {"/things/{id}": {"get": op}}})
}

fn path(name: &str) -> Value {
    json!({"name": name, "in": "path", "required": true, "schema": {"type": "string"}})
}

fn query(name: &str, required: bool, kind: &str) -> Value {
    json!({"name": name, "in": "query", "required": required, "schema": {"type": kind}})
}

fn thing() -> Value {
    json!({"type": "object", "required": ["id", "name"],
        "properties": {"id": {"type": "integer"}, "name": {"type": "string"}, "state": {"type": "string", "enum": ["a", "b"]}}})
}

fn base() -> Value {
    doc(
        json!([path("id"), query("limit", false, "integer")]),
        Value::Null,
        thing(),
    )
}

fn found(old: &Value, new: &Value) -> Vec<String> {
    breaking(old, new).into_iter().map(|b| b.what).collect()
}

fn mentions(list: &[String], words: &str) -> bool {
    list.iter().any(|l| l.contains(words))
}

#[test]
fn the_same_document_breaks_nothing() {
    assert_eq!(found(&base(), &base()), Vec::<String>::new());
}

#[test]
fn a_new_route_a_new_optional_parameter_and_a_new_field_pass() {
    let mut new = base();
    new["paths"]["/other"] = json!({"post": {"responses": {"201": {"description": "made"}}}});
    new["paths"]["/things/{id}"]["get"]["parameters"]
        .as_array_mut()
        .unwrap()
        .push(query("offset", false, "integer"));
    let schema = &mut new["paths"]["/things/{id}"]["get"]["responses"]["200"]["content"]
        ["application/json"]["schema"];
    schema["properties"]["note"] = json!({"type": "string"});
    assert_eq!(found(&base(), &new), Vec::<String>::new());
}

#[test]
fn a_removed_or_renamed_route_fails_and_the_name_of_a_path_parameter_does_not_matter() {
    let mut gone = base();
    gone["paths"] = json!({});
    assert_eq!(found(&base(), &gone), vec!["removed route GET /things/{}"]);
    let mut renamed = base();
    renamed["paths"]["/stuff/{id}"] = renamed["paths"]["/things/{id}"].take();
    renamed["paths"]
        .as_object_mut()
        .unwrap()
        .remove("/things/{id}");
    assert!(mentions(
        &found(&base(), &renamed),
        "removed route GET /things"
    ));
    let same = doc(
        json!([path("key"), query("limit", false, "integer")]),
        Value::Null,
        thing(),
    );
    let mut as_key = same.clone();
    as_key["paths"]["/things/{key}"] = as_key["paths"]["/things/{id}"].take();
    as_key["paths"]
        .as_object_mut()
        .unwrap()
        .remove("/things/{id}");
    assert_eq!(found(&base(), &as_key), Vec::<String>::new());
}

#[test]
fn a_removed_parameter_a_new_required_one_and_one_that_becomes_required_fail() {
    let without = doc(json!([path("id")]), Value::Null, thing());
    assert!(mentions(
        &found(&base(), &without),
        "the query parameter limit was removed"
    ));
    let more = doc(
        json!([
            path("id"),
            query("limit", false, "integer"),
            query("q", true, "string")
        ]),
        Value::Null,
        thing(),
    );
    assert!(mentions(
        &found(&base(), &more),
        "a new required query parameter q"
    ));
    let now_required = doc(
        json!([path("id"), query("limit", true, "integer")]),
        Value::Null,
        thing(),
    );
    assert!(mentions(
        &found(&base(), &now_required),
        "the query parameter limit is now required"
    ));
    let narrowed = doc(
        json!([path("id"), query("limit", false, "boolean")]),
        Value::Null,
        thing(),
    );
    assert!(mentions(&found(&base(), &narrowed), "the type changed"));
}

#[test]
fn a_field_removed_from_an_answer_fails() {
    let mut new = base();
    let schema = &mut new["paths"]["/things/{id}"]["get"]["responses"]["200"]["content"]
        ["application/json"]["schema"];
    schema["properties"].as_object_mut().unwrap().remove("name");
    let list = found(&base(), &new);
    assert!(
        mentions(&list, "answer 200 (application/json).name was removed"),
        "{list:?}"
    );
}

#[test]
fn an_answer_may_only_promise_more_and_a_request_may_only_accept_more() {
    let with = |f: &dyn Fn(&mut Value)| {
        let mut new = base();
        f(
            &mut new["paths"]["/things/{id}"]["get"]["responses"]["200"]["content"]
                ["application/json"]["schema"],
        );
        new
    };
    // An answer with a new value, a new type or a field that is not always there breaks a client.
    let more_values = with(&|s| s["properties"]["state"]["enum"] = json!(["a", "b", "c"]));
    assert!(mentions(
        &found(&base(), &more_values),
        "the values it allows changed"
    ));
    let other = with(&|s| s["properties"]["id"] = json!({"type": "string"}));
    assert!(mentions(
        &found(&base(), &other),
        "the type changed from integer to string"
    ));
    let optional = with(&|s| s["required"] = json!(["id"]));
    assert!(mentions(
        &found(&base(), &optional),
        "name is not always there"
    ));
    // An answer with fewer values, or a number that is always a whole number, does not.
    let fewer = with(&|s| s["properties"]["state"]["enum"] = json!(["a"]));
    assert_eq!(found(&base(), &fewer), Vec::<String>::new());
    // A request: the same changes the other way round.
    let request = |schema: Value| {
        doc(
            json!([path("id")]),
            json!({"required": true, "content": {"application/json": {"schema": schema}}}),
            thing(),
        )
    };
    let old = request(
        json!({"type": "object", "required": ["a"], "properties": {"a": {"type": "integer"}, "k": {"type": "string", "enum": ["x"]}}}),
    );
    let wider = request(
        json!({"type": "object", "required": ["a"], "properties": {"a": {"type": "number"}, "k": {"type": "string", "enum": ["x", "y"]}, "b": {"type": "string"}}}),
    );
    assert_eq!(found(&old, &wider), Vec::<String>::new());
    let narrower = request(
        json!({"type": "object", "required": ["a", "b"], "properties": {"a": {"type": "integer", "minimum": 1}, "k": {"type": "string", "enum": []}, "b": {"type": "string"}}}),
    );
    let list = found(&old, &narrower);
    assert!(mentions(&list, ".b is a new required input"), "{list:?}");
    assert!(
        mentions(&list, "minimum is stricter") && mentions(&list, "the values it allows changed")
    );
}

#[test]
fn an_optional_body_made_required_and_a_removed_answer_and_sign_in_fail() {
    // A route the release described without a body: a body described now is a description, not a new input (issue #717).
    let mut new = base();
    new["paths"]["/things/{id}"]["get"]["requestBody"] =
        json!({"required": true, "content": {"application/json": {"schema": {"type": "object"}}}});
    assert_eq!(found(&base(), &new), Vec::<String>::new());
    // That exemption holds only for a release that describes no body anywhere (0.1.0). A release that describes bodies
    // described every one, so a required body on a route it described without one is a new input (issue #816).
    let mut described = base();
    described["paths"]["/other"] =
        json!({"post": {"requestBody": {"required": true}, "responses": {}}});
    let mut added = described.clone();
    added["paths"]["/things/{id}"]["get"]["requestBody"] =
        new["paths"]["/things/{id}"]["get"]["requestBody"].clone();
    assert_eq!(
        found(&described, &added),
        ["GET /things/{}: a new required request body"]
    );
    added["paths"]["/things/{id}"]["get"]["requestBody"]["required"] = json!(false);
    assert_eq!(found(&described, &added), Vec::<String>::new());
    let mut optional = new.clone();
    optional["paths"]["/things/{id}"]["get"]["requestBody"]["required"] = json!(false);
    assert!(mentions(
        &found(&optional, &new),
        "the request body is now required"
    ));
    // A body the release described, gone from this branch: a client that sends it is now refused.
    assert!(mentions(
        &found(&optional, &base()),
        "the request body was removed"
    ));
    let mut fewer = base();
    fewer["paths"]["/things/{id}"]["get"]["responses"] = json!({"204": {"description": "none"}});
    assert!(mentions(
        &found(&base(), &fewer),
        "the answer 200 was removed"
    ));
    let mut guarded = base();
    guarded["paths"]["/things/{id}"]["get"]["security"] = json!([{"bearer": []}]);
    assert!(mentions(
        &found(&base(), &guarded),
        "it now needs a signed-in caller"
    ));
    let mut open = guarded.clone();
    open["paths"]["/things/{id}"]["get"]["security"] = json!([{}, {"bearer": []}]);
    assert_eq!(found(&guarded, &open), Vec::<String>::new());
}

#[test]
fn references_are_followed_in_both_documents() {
    let with_ref = |props: Value| {
        let mut d = base();
        d["paths"]["/things/{id}"]["get"]["responses"]["200"]["content"]["application/json"]
            ["schema"] = json!({"$ref": "#/components/schemas/Thing"});
        d["components"] = json!({"schemas": {"Thing": {"type": "object", "properties": props}}});
        d
    };
    let old = with_ref(json!({"id": {"type": "integer"}, "name": {"type": "string"}}));
    let new = with_ref(json!({"id": {"type": "integer"}}));
    assert!(mentions(&found(&old, &new), ".name was removed"));
    assert_eq!(found(&old, &old), Vec::<String>::new());
}

#[test]
fn a_route_is_announced_when_it_is_deprecated_and_describes_the_two_headers() {
    let route = |op: Value| json!({"paths": {"/old": {"get": op}}});
    let plain = route(json!({"responses": {"200": {"description": "ok"}}}));
    let marked = route(
        json!({"deprecated": true, "responses": {"200": {"description": "ok", "headers": {"Deprecation": {}, "Sunset": {}}}}}),
    );
    let half = route(json!({"deprecated": true, "responses": {"200": {"description": "ok"}}}));
    let gone = json!({"paths": {}});
    let announced = |old: &Value| breaking(old, &gone)[0].announced;
    assert_eq!(announced(&plain), Some(false));
    assert_eq!(announced(&half), Some(false));
    assert_eq!(announced(&marked), Some(true));
}
