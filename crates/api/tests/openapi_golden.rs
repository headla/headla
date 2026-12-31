//! The generated OpenAPI document equals the checked-in golden file `openapi.golden.json`.
//!
//! An API change shows up here: a route, a field or a status code that is added, changed or removed
//! changes the document, and the pull request has to carry the new golden file, so a reviewer sees
//! the change to the public API in the diff. To update the file after a deliberate change run
//! `cargo test -p headla-api --test openapi_golden -- --ignored bless`.

use headla_api::ApiDoc;
use headla_testkit::router_list::routes_of;
use serde_json::{json, Value};
use std::fs;
use std::path::PathBuf;
use utoipa::OpenApi;

fn golden_path() -> PathBuf {
    headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("tests/openapi.golden.json")
}

/// The document as pretty JSON with a closing newline (what the golden file holds).
fn generated() -> String {
    let mut text = serde_json::to_string_pretty(&ApiDoc::openapi()).unwrap_or_default();
    text.push('\n');
    text
}

/// The first line where two texts differ: (line number, golden line, generated line).
fn first_difference(golden: &str, now: &str) -> Option<(usize, String, String)> {
    let (mut a, mut b) = (golden.lines(), now.lines());
    for number in 1.. {
        match (a.next(), b.next()) {
            (None, None) => return None,
            (x, y) if x == y => {}
            (x, y) => {
                let show = |l: Option<&str>| l.unwrap_or("(end of file)").to_string();
                return Some((number, show(x), show(y)));
            }
        }
    }
    None
}

#[test]
fn the_openapi_document_equals_the_golden_file() {
    let now = generated();
    assert!(now.len() > 1000, "the generated document is empty");
    let golden = fs::read_to_string(golden_path()).unwrap_or_default();
    if let Some((line, was, is)) = first_difference(&golden, &now) {
        panic!(
            "the OpenAPI document changed (first difference at line {line}):\n  golden:    {was}\n  generated: {is}\n\
             If the API change is deliberate, update the file in the same pull request: \
             cargo test -p headla-api --test openapi_golden -- --ignored bless"
        );
    }
}

#[test]
fn a_planted_change_is_found_and_equal_texts_are_not() {
    assert_eq!(first_difference("a\nb\n", "a\nb\n"), None);
    assert_eq!(
        first_difference("a\nb\n", "a\nc\n"),
        Some((2, "b".into(), "c".into()))
    );
    assert_eq!(
        first_difference("a\n", "a\nb\n"),
        Some((2, "(end of file)".into(), "b".into()))
    );
    let doc = generated();
    let changed = doc.replacen("\"openapi\"", "\"openapi_changed\"", 1);
    assert!(first_difference(&doc, &changed).is_some());
}

/// Every operation of the document: (`METHOD /path`, operation).
fn operations(doc: &Value) -> Vec<(String, &Value)> {
    let paths = doc["paths"].as_object().into_iter().flatten();
    let ops = paths.flat_map(|(path, item)| {
        let methods = item.as_object().into_iter().flatten();
        methods.map(move |(m, op)| (format!("{} {path}", m.to_uppercase()), op))
    });
    ops.filter(|(_, op)| op.get("responses").is_some())
        .collect()
}

/// Does a request body or an answer carry a schema for one of its media types?
fn has_schema(holder: &Value) -> bool {
    let media = holder["content"].as_object().into_iter().flatten();
    media.map(|(_, m)| m).any(|m| m.get("schema").is_some())
}

/// What an operation fails to describe (issue #562): a schema of its answers (204 and the redirects carry no body) and of its
/// request body, and a default answer with problem details for every status it does not list.
fn gaps(at: &str, op: &Value) -> Vec<String> {
    let mut out = vec![];
    let answers = op["responses"].as_object().into_iter().flatten();
    for (status, answer) in answers {
        let empty = matches!(status.as_str(), "204" | "302" | "303" | "307");
        if status.starts_with('2') && !empty && !has_schema(answer) {
            out.push(format!("{at}: answer {status} has no schema"));
        }
        let error = !status.starts_with('2') && !status.starts_with('3');
        if error && !has_schema(answer) {
            out.push(format!("{at}: answer {status} has no schema"));
        }
    }
    if op["responses"]["default"]["content"]["application/problem+json"]["schema"].is_null() {
        out.push(format!("{at}: no default problem answer"));
    }
    if op.get("requestBody").is_some_and(|b| !has_schema(b)) {
        out.push(format!("{at}: the request body has no schema"));
    }
    out
}

#[test]
fn the_document_describes_the_public_routes() {
    let doc = serde_json::to_value(ApiDoc::openapi()).unwrap_or_default();
    let paths = doc["paths"].as_object().map(|p| p.len()).unwrap_or(0);
    assert!(paths >= 20, "only {paths} paths in the document");
    assert!(
        doc["paths"]["/auth/2fa"].is_object(),
        "the two-factor routes are described"
    );
    // Issue #562: every operation describes its input and its answers, so a fuzzer or a client generator has them.
    let ops = operations(&doc);
    assert!(ops.len() >= 120, "only {} operations", ops.len());
    // Issue #1375: the document names the routes of the router itself, so a handler left out of the list in `http/openapi/mod.rs` is found.
    let mut named: Vec<&String> = ops.iter().map(|(at, _)| at).collect();
    named.sort();
    let served = routes_of(&headla_api::http::routes::routes());
    assert_eq!(named, served.iter().collect::<Vec<_>>());
    let missing: Vec<String> = ops.iter().flat_map(|(at, op)| gaps(at, op)).collect();
    assert_eq!(missing, Vec::<String>::new());
    let bearer = &doc["components"]["securitySchemes"]["bearer"];
    assert_eq!(
        (&bearer["type"], &bearer["scheme"]),
        (&json!("http"), &json!("bearer"))
    );
    let login = &doc["paths"]["/auth/login"]["post"];
    assert_eq!(
        login["requestBody"]["content"]["application/json"]["schema"]["$ref"],
        json!("#/components/schemas/Login")
    );
    assert!(login.get("security").is_none(), "signing in needs no token");
}

/// The names of the query parameters of one operation.
fn query_names(op: &Value) -> Vec<&str> {
    let all = op["parameters"].as_array().into_iter().flatten();
    all.filter(|p| p["in"] == "query")
        .filter_map(|p| p["name"].as_str())
        .collect()
}

/// The operation `method path` of the generated document.
fn operation(doc: &Value, method: &str, path: &str) -> Value {
    doc["paths"][path][method].clone()
}

// Moved out of `the_document_describes_the_public_routes`, which would grow over 50 lines with these checks.
#[test]
fn the_query_parameters_a_handler_reads_are_described() {
    let doc = serde_json::to_value(ApiDoc::openapi()).unwrap_or_default();
    let item_query = [
        "fields",
        "filter",
        "search",
        "sort",
        "limit",
        "offset",
        "page",
        "count",
        "aggregate",
    ];
    let expected: [(&str, &str, &[&str]); 4] = [
        ("get", "/items/{collection}", &item_query),
        (
            "get",
            "/activity",
            &["collection", "item", "action", "user", "from", "to", "role"],
        ),
        ("get", "/jobs", &["state", "name"]),
        (
            "get",
            "/auth/{method}/callback",
            &["code", "state", "error"],
        ),
    ];
    for (method, path, wanted) in expected {
        let op = operation(&doc, method, path);
        let names = query_names(&op);
        for name in wanted {
            assert!(
                names.contains(name),
                "{method} {path} does not describe `{name}`: {names:?}"
            );
        }
    }
}

// Split from `the_query_parameters_a_handler_reads_are_described`, which would grow over 50 lines with these checks.
#[test]
fn the_job_states_are_listed_and_the_items_list_names_its_sign_in() {
    let doc = serde_json::to_value(ApiDoc::openapi()).unwrap_or_default();
    let list = operation(&doc, "get", "/items/{collection}");
    let jobs = operation(&doc, "get", "/jobs");
    let state = jobs["parameters"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|p| p["name"] == "state");
    let states = state
        .map(|p| p["schema"]["enum"].clone())
        .unwrap_or_default();
    assert_eq!(
        states,
        json!(["queued", "running", "done", "failed", "cancelled"])
    );
    assert!(list["security"]
        .as_array()
        .is_some_and(|s| s.iter().any(|r| r.get("bearer").is_some())));
}

// Closest test: `the_document_describes_the_public_routes`, which checks that bodies have a schema at all; this checks
// what two bodies say, and that test is at its 50-line limit.
#[test]
fn a_batch_update_and_an_upload_describe_their_own_bodies() {
    let doc = serde_json::to_value(ApiDoc::openapi()).unwrap_or_default();
    let patch = operation(&doc, "patch", "/items/{collection}");
    let named = &patch["requestBody"]["content"]["application/json"]["schema"]["$ref"];
    let name = named
        .as_str()
        .and_then(|r| r.rsplit('/').next())
        .unwrap_or("");
    let schema = &doc["components"]["schemas"][name];
    let forms = schema["anyOf"].as_array().cloned().unwrap_or_default();
    assert_eq!(forms.len(), 3, "{schema}");
    assert_eq!(forms[0]["items"]["required"], json!(["id"]));
    assert_eq!(forms[1]["required"], json!(["keys", "data"]));
    assert_eq!(forms[2]["type"], "object");
    let upload = operation(&doc, "post", "/files");
    let media = upload["requestBody"]["content"]
        .as_object()
        .map(|m| m.keys().cloned().collect::<Vec<_>>());
    assert_eq!(media, Some(vec!["multipart/form-data".to_string()]));
    let not_json = &upload["responses"]["415"]["description"];
    assert!(
        !not_json
            .as_str()
            .unwrap_or("application/json")
            .contains("application/json"),
        "{not_json}"
    );
    let create = operation(&doc, "post", "/items/{collection}");
    assert_eq!(
        create["responses"]["415"]["description"],
        "The body is not application/json"
    );
    // A body is required exactly when the route refuses a request without one (issue #717).
    let required =
        |method: &str, path: &str| operation(&doc, method, path)["requestBody"]["required"] == true;
    assert!(required("post", "/auth/login") && required("post", "/files"));
    assert!(!required("delete", "/auth/sessions"));
    assert!(operation(&doc, "delete", "/auth/sessions")["requestBody"].is_object());
}

// Closest test: `a_planted_change_is_found_and_equal_texts_are_not`, which plants changes for `first_difference`; this plants
// operations for `gaps`, another function with other inputs, so it is a test of its own.
#[test]
fn a_planted_gap_in_an_operation_is_found() {
    let problem =
        json!({"application/problem+json": {"schema": {"$ref": "#/components/schemas/Problem"}}});
    let whole = json!({"responses": {"200": {"content": {"application/json": {"schema": {}}}}, "404": {"content": problem},
        "default": {"content": problem}}, "requestBody": {"content": {"application/json": {"schema": {}}}}});
    assert_eq!(gaps("GET /x", &whole), Vec::<String>::new());
    let bare = json!({"responses": {"200": {"description": "x"}, "204": {"description": "gone"}, "404": {"description": "no"}},
        "requestBody": {"description": "y"}});
    assert_eq!(
        gaps("GET /x", &bare),
        vec![
            "GET /x: answer 200 has no schema",
            "GET /x: answer 404 has no schema",
            "GET /x: no default problem answer",
            "GET /x: the request body has no schema",
        ]
    );
}

/// Rewrite the golden file from the code. Run on purpose, never in the gate.
#[test]
#[ignore = "writes the golden file; run it on purpose after a deliberate API change"]
fn bless() {
    assert!(
        fs::write(golden_path(), generated()).is_ok(),
        "could not write the golden file"
    );
}
