//! Every route outside items and files names the shape of its success answer (issue #718).
//!
//! The answer of a system route (users, roles, tokens, webhooks, jobs, sessions, settings, the model) has fixed fields, so the
//! document names them: `{"data": <shape>}`. Only the item and file routes answer with the untyped envelope (`Data`, or the
//! counted `Listed`), since their fields are the project's own.
//!
//! The closest test is `the_document_describes_the_public_routes` in `openapi_golden.rs`, which checks that every answer has a
//! schema at all. It cannot be extended: it is at the 50-line limit of a function, and that file is near the 300-line limit.

use headla_api::ApiDoc;
use headla_testkit::http::conform::misfits;
use serde_json::{json, Value};
use utoipa::OpenApi;

/// The routes whose answers hold a project's own fields, and so keep the untyped envelope.
const OWN_FIELDS: [&str; 3] = ["/items", "/files", "/assets"];

/// The untyped envelopes: an answer that names one of these says nothing about its fields.
const UNTYPED: [&str; 3] = [
    "#/components/schemas/Data",
    "#/components/schemas/Listed",
    "#/components/schemas/List",
];

/// The free-form object: `data` (or a raw answer) that refers to it says nothing about its fields either.
const FREE_FORM: &str = "#/components/schemas/Object";

/// The JSON types that are a whole shape on their own (`"pong"`, a count), with no fields to name.
const PLAIN: [&str; 4] = ["string", "integer", "number", "boolean"];

/// Is `path` an item or file route (`/items`, `/items/{collection}`, but not `/itemsets`)?
fn own_fields(path: &str) -> bool {
    OWN_FIELDS
        .iter()
        .any(|root| path == *root || path.starts_with(&format!("{root}/")))
}

/// The fields of system shapes whose value the project or a registry entry defines itself, as (shape, field), so they stay
/// free-form (review of #718, #829): the fields of an item before and after a change, the options of a control or a
/// format, a default of the field's own type, the payload of each kind of job, the filters of a row policy, the presets
/// of a grant (fields of the project's own collection, issue #1310), and the tokens of a theme a person made.
const FREE_FIELDS: [(&str, &str); 10] = [
    ("Entry", "before"),
    ("Entry", "after"),
    ("FieldMeta", "control_options"),
    ("FieldMeta", "format_options"),
    ("FieldSchema", "default_value"),
    ("Grant", "presets"),
    ("Job", "payload"),
    ("Policy", "check"),
    ("Policy", "using"),
    ("Preferences", "custom_theme"),
];

/// Does `schema` name a shape? A plain type does; a reference does when it is not an untyped envelope or the free-form
/// object and the shared schema it points to does. An object names a shape when it lists its fields and each field does
/// (or is one of `FREE_FIELDS`), a list when its items do, a choice (`oneOf`) or a merge (`allOf`, from a flattened field)
/// when each part does, and a map (`EventCounts`) when its values do.
fn names_a_shape(doc: &Value, schema: &Value) -> bool {
    Walk { doc, stack: vec![] }.names(schema, "")
}

/// A walk through a schema and the shared schemas it refers to; `stack` holds the shared schemas being walked, so a shape
/// that refers to itself counts as named.
struct Walk<'a> {
    doc: &'a Value,
    stack: Vec<String>,
}

impl Walk<'_> {
    /// Does `schema`, a part of the shared schema `owner`, name a shape?
    fn names(&mut self, schema: &Value, owner: &str) -> bool {
        if let Some(target) = schema["$ref"].as_str() {
            return self.shared(target);
        }
        let parts = ["oneOf", "anyOf", "allOf"].map(|k| schema[k].as_array());
        if let Some(parts) = parts.into_iter().flatten().next() {
            return !parts.is_empty() && parts.iter().all(|p| self.names(p, owner));
        }
        if let Some(fields) = schema["properties"].as_object() {
            let mut all = !fields.is_empty();
            for (name, field) in fields {
                let free = FREE_FIELDS.contains(&(owner, name.as_str()));
                all = all && (free || self.names(field, owner));
            }
            return all;
        }
        self.typed(schema, owner)
    }

    /// A schema with no fields: plain types (`null` among them), a list of shapes, or a map of shapes.
    fn typed(&mut self, schema: &Value, owner: &str) -> bool {
        let types: Vec<&str> = match &schema["type"] {
            Value::String(t) => vec![t.as_str()],
            Value::Array(all) => all.iter().filter_map(Value::as_str).collect(),
            _ => vec![],
        };
        let real: Vec<&str> = types.iter().copied().filter(|t| *t != "null").collect();
        if !types.is_empty() && real.iter().all(|t| PLAIN.contains(t)) {
            return true;
        }
        match real.as_slice() {
            ["array"] => self.names(&schema["items"], owner),
            _ if schema["additionalProperties"].is_object() => {
                self.names(&schema["additionalProperties"], owner)
            }
            _ => false,
        }
    }

    /// Does the shared schema `target` points to name a shape?
    fn shared(&mut self, target: &str) -> bool {
        if UNTYPED.contains(&target) || target == FREE_FORM {
            return false;
        }
        let name = target.rsplit('/').next().unwrap_or("");
        if self.stack.iter().any(|s| s == name) {
            return true;
        }
        self.stack.push(name.to_string());
        let doc = self.doc;
        let named = self.names(&doc["components"]["schemas"][name], name);
        self.stack.pop();
        named
    }
}

/// The success answers of the document's system routes that name no shape, as `METHOD /path status`. An answer with no
/// JSON body (`204`) has nothing to name.
fn untyped(doc: &Value) -> Vec<String> {
    let mut out = vec![];
    let paths = doc["paths"].as_object().into_iter().flatten();
    for (path, item) in paths.filter(|(p, _)| !own_fields(p)) {
        for (method, op) in item.as_object().into_iter().flatten() {
            let answers = op["responses"].as_object().into_iter().flatten();
            for (status, answer) in answers.filter(|(s, _)| s.starts_with('2')) {
                let json = &answer["content"]["application/json"];
                if json.is_object() && !names_a_shape(doc, &json["schema"]) {
                    out.push(format!("{} {path} {status}", method.to_uppercase()));
                }
            }
        }
    }
    out
}

#[test]
fn every_system_route_names_its_answer_shape() {
    let doc = serde_json::to_value(ApiDoc::openapi()).unwrap_or_default();
    assert_eq!(untyped(&doc), Vec::<String>::new());
    // The item routes keep the untyped envelope: the check above skips them on purpose, not because they are gone.
    let list = &doc["paths"]["/items/{collection}"]["get"]["responses"]["200"];
    assert_eq!(
        list["content"]["application/json"]["schema"]["$ref"],
        UNTYPED[1]
    );
}

/// The schema the `200` answer of `GET path` names, followed through its `$ref` to the shared schema.
fn answer_of<'a>(doc: &'a Value, path: &str) -> &'a Value {
    let named = &doc["paths"][path]["get"]["responses"]["200"]["content"]["application/json"]
        ["schema"]["$ref"];
    let name = named
        .as_str()
        .and_then(|r| r.rsplit('/').next())
        .unwrap_or("");
    &doc["components"]["schemas"][name]
}

#[test]
fn a_named_answer_holds_its_shape_under_data() {
    let doc = serde_json::to_value(ApiDoc::openapi()).unwrap_or_default();
    let roles = answer_of(&doc, "/roles");
    assert_eq!(roles["required"], json!(["data"]), "{roles}");
    assert_eq!(
        roles["properties"]["data"]["items"]["$ref"],
        "#/components/schemas/Role"
    );
    let role = &doc["components"]["schemas"]["Role"];
    assert!(role["properties"]["is_superuser"].is_object(), "{role}");
    // The settings keep the fields of a section this shape does not know yet, so the schema is open to them (#829).
    let settings = &doc["components"]["schemas"]["Settings"];
    let open = &settings["additionalProperties"];
    assert!(open == &json!(true) || open.is_object(), "{settings}");
    let later = json!({"project_name": "Headla", "storage_quota_mb": 512});
    assert_eq!(misfits(&doc, settings, &later, "s"), Vec::<String>::new());
    // The key of a search hit is a whole number or a UUID, and the document says so (#829).
    let key = &doc["components"]["schemas"]["Hit"]["properties"]["key"];
    let kinds = json!([{"type": "integer"}, {"type": "string"}]);
    assert_eq!(key["oneOf"], kinds, "{key}");
    let said = "The key of the item: a whole number or a UUID";
    assert_eq!(key["description"], said, "{key}");
    let jobs = answer_of(&doc, "/jobs");
    assert!(jobs["properties"]["count"].is_object(), "{jobs}");
    assert_eq!(
        jobs["properties"]["data"]["items"]["$ref"],
        "#/components/schemas/Job"
    );
}

#[test]
fn a_planted_untyped_answer_is_found_and_item_routes_are_not() {
    let answer =
        |schema: Value| json!({"200": {"content": {"application/json": {"schema": schema}}}});
    let named = |r: &str| answer(json!({"$ref": r}));
    let doc = json!({"paths": {
        "/roles": {"get": {"responses": named(UNTYPED[0])}},
        "/jobs": {"get": {"responses": named(UNTYPED[1])}},
        "/server/health": {"get": {"responses": named(FREE_FORM)}},
        "/sessions": {"get": {"responses": named("#/components/schemas/Data_Loose")}},
        "/tokens": {"get": {"responses": answer(json!({}))}},
        "/webhooks": {"get": {"responses": answer(json!({"type": "object"}))}},
        "/users": {"get": {"responses": named("#/components/schemas/Data_User")}},
        "/server/ping": {"get": {"responses": answer(json!({"type": "string"}))}},
        "/auth/logout": {"post": {"responses": {"204": {"description": "Signed out"}}}},
        "/items/{collection}": {"get": {"responses": named(UNTYPED[1])}},
        "/files/{id}": {"get": {"responses": named(FREE_FORM)}},
        "/itemsets": {"get": {"responses": named(UNTYPED[2])}},
        // A typed shape with an untyped field names no shape (#829); a field the project defines itself, and a shape that
        // refers to itself, do.
        "/renames": {"post": {"responses": named("#/components/schemas/Renamed")}},
        "/jobs/{id}": {"get": {"responses": named("#/components/schemas/Job")}},
        "/tree": {"get": {"responses": named("#/components/schemas/Node")}},
    }, "components": {"schemas": {
        "Renamed": {"properties": {"impact": {"type": "string"}, "made": {}}},
        "Job": {"properties": {"id": {"type": "string"}, "payload": {}}},
        "Node": {"properties": {"parent": {"oneOf": [{"type": "null"}, {"$ref": "#/components/schemas/Node"}]}}},
        "Data_Loose": {"properties": {"data": {"$ref": FREE_FORM}}},
        "Data_User": {"properties": {"data": {"type": "array", "items": {"$ref": "#/components/schemas/User"}}}},
        "User": {"properties": {"id": {"type": "string"}}},
    }}});
    let mut found = untyped(&doc);
    found.sort();
    let expected = [
        "GET /itemsets 200",
        "GET /jobs 200",
        "GET /roles 200",
        "GET /server/health 200",
        "GET /sessions 200",
        "GET /tokens 200",
        "GET /webhooks 200",
        "POST /renames 200",
    ];
    assert_eq!(found, expected);
}

/// Issue #1163: a write to a person's account is refused when their roles changed since it was checked, and a new address when it is
/// taken; the document says so.
/// The closest test is `every_system_route_names_its_answer_shape` above, which is about the success answers.
#[test]
fn every_change_of_an_account_names_the_reasons_of_its_refusal() {
    let doc = serde_json::to_value(ApiDoc::openapi()).unwrap_or_default();
    for (method, path) in [
        ("patch", "/users/me"),
        ("patch", "/users/{id}"),
        ("delete", "/users/{id}"),
        ("post", "/users/{id}/invite"),
        ("delete", "/users/{id}/sessions"),
        ("delete", "/users/{id}/sessions/{session}"),
        ("delete", "/users/{id}/2fa"),
        ("post", "/users/{id}/unlock"),
    ] {
        let refused = &doc["paths"][path][method]["responses"]["409"];
        let text = refused["description"].as_str().unwrap_or_default();
        assert!(
            text.contains("person's roles changed"),
            "{method} {path}: {refused}"
        );
        let schema = &refused["content"]["application/problem+json"]["schema"]["$ref"];
        assert_eq!(schema, "#/components/schemas/Problem", "{method} {path}");
    }
    // Only this change can name an address that is taken: one's own address changes through its confirmation link.
    let taken = &doc["paths"]["/users/{id}"]["patch"]["responses"]["409"]["description"];
    let text = taken.as_str().unwrap_or_default();
    assert!(
        text.contains("email address belongs to another user"),
        "{taken}"
    );
}

/// Issue #1853. Closest test: the one above, whose reason is the same text for every route.
#[test]
fn a_publish_names_the_refusal_of_a_changed_draft() {
    let doc = serde_json::to_value(ApiDoc::openapi()).unwrap_or_default();
    for item in ["/items/{collection}/{id}", "/files/{id}"] {
        for path in [format!("{item}/publish"), format!("{item}/schedules")] {
            let refused = &doc["paths"][&path]["post"]["responses"]["409"]["description"];
            let text = refused.as_str().unwrap_or_default();
            assert!(text.contains("changed since the version"), "{path}: {text}");
        }
    }
}
