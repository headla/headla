//! The example requests of the API reference (`crates/arch/api-examples/*.json`) and of `docs/queries.md` are requests the server takes
//! (issue #1383): each body fits the schema the OpenAPI document gives for it, and the server
//! carries out each command of the pages, on things that exist, unless the test names why the demo project refuses it.
//!
//! The closest test is `the_system_answers_fit_the_shapes_the_document_names` in `system_answers.rs`; it is not extended, because it
//! checks the answers to requests of its own, and this one checks the requests that are written in the documentation.

#[path = "reference_examples/commands.rs"]
mod commands;
mod common;

use axum::http::header::{HeaderValue, CONTENT_TYPE};
use commands::{commands, encoded, existing, turn, written, Body, Command, REFUSED};
use headla_testkit::http::conform::misfits;
use headla_testkit::http::request;
use headla_testkit::{with_env, ADMIN_PW};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;

fn repository() -> PathBuf {
    headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Every example by `METHOD /path`.
fn examples() -> Map<String, Value> {
    let files = fs::read_dir(repository().join("crates/arch/api-examples")).unwrap();
    let texts = files.map(|f| fs::read_to_string(f.unwrap().path()).unwrap());
    texts
        .flat_map(|t| serde_json::from_str::<Map<String, Value>>(&t).unwrap())
        .collect()
}

#[test]
fn every_example_body_fits_its_schema() {
    let doc = common::DOC.doc();
    let mut checked = 0;
    let mut wrong = vec![];
    for (key, example) in examples() {
        let (method, path) = key.split_once(' ').unwrap();
        let op = &doc["paths"][path][method.to_lowercase()];
        let schema = &op["requestBody"]["content"]["application/json"]["schema"];
        if let Some(body) = example.get("body") {
            assert!(schema.is_object(), "{key} takes no JSON body");
            wrong.extend(misfits(doc, schema, body, &key));
            checked += 1;
        }
        for pair in example["query"].as_array().into_iter().flatten() {
            let name = pair.as_str().unwrap().split('=').next().unwrap();
            let known = op["parameters"].as_array().into_iter().flatten();
            let there = known
                .into_iter()
                .any(|p| p["in"] == "query" && p["name"] == name);
            assert!(there, "{key} has no query parameter {name}");
        }
    }
    assert_eq!(wrong, Vec::<String>::new());
    assert!(checked >= 55, "only {checked} bodies");
}

/// The answer to a form of `fields`, sent as `curl -F` sends it; a picture stands for each file.
async fn posted_form(
    app: &axum::Router,
    uri: &str,
    admin: &str,
    fields: &[String],
) -> (u16, Value) {
    let mut form = vec![];
    for field in fields {
        let (name, value) = field.split_once('=').unwrap();
        let (file, bytes) = match value.strip_prefix('@') {
            Some(file) => (
                format!("; filename=\"{file}\""),
                headla_testkit::pictures::HALVES_JPEG,
            ),
            None => (String::new(), value.as_bytes()),
        };
        let head =
            format!("--cut\r\nContent-Disposition: form-data; name=\"{name}\"{file}\r\n\r\n");
        form.extend([head.as_bytes(), bytes, b"\r\n"].concat());
    }
    form.extend(b"--cut--\r\n");
    let mut req = request("POST", uri, Some(admin), "");
    let kind = HeaderValue::from_static("multipart/form-data; boundary=cut");
    req.headers_mut().insert(CONTENT_TYPE, kind);
    *req.body_mut() = form.into();
    common::call(app, req).await
}

/// The answer to `command`, sent to `uri`, and the members of its body that the answer does not hold.
async fn answered(app: &axum::Router, command: &Command, uri: &str) -> (u16, Value, Vec<String>) {
    let admin = common::sign_in(app, "admin@example.com", ADMIN_PW).await;
    let method = command.method.as_str();
    match &command.body {
        Body::Text(text) => {
            let text = text.replace("[42,43]", "[2,3]");
            let (status, v) = common::send(app, method, uri, Some(&admin), &text).await;
            let ignored = not_answered(&written(method, &command.uri), &text, &v);
            (status, v, ignored)
        }
        Body::DataOf(source) => {
            let (status, v) = common::send(app, "GET", source, Some(&admin), "").await;
            assert_eq!(status, 200, "GET {source}: {v}");
            let file = v["data"].to_string();
            let (status, v) = common::send(app, method, uri, Some(&admin), &file).await;
            (status, v, vec![])
        }
        Body::Form(fields) => {
            let (status, v) = posted_form(app, uri, &admin, fields).await;
            let kept = |f: &&String| {
                let (name, value) = f.split_once('=').unwrap();
                value.starts_with('@') || v["data"][name] == value
            };
            let ignored = fields.iter().filter(|f| !kept(f)).cloned().collect();
            (status, v, ignored)
        }
    }
}

/// Did the server do what the example says, or refuse it for a reason that has nothing to do with what it says?
fn carried_out(command: &str, status: u16, v: &Value) -> bool {
    match REFUSED.iter().find(|(refused, _)| *refused == command) {
        Some((_, refusal)) => status == *refusal,
        None => (200..400).contains(&status) || made_up_secret(status, v),
    }
}

/// The members of a body that the answer does not hold: a member the server does not know is left out without a word. Only for the
/// bodies the document gives as an object with any member, where the schema test cannot see a wrong one.
fn not_answered(command: &str, body: &str, v: &Value) -> Vec<String> {
    if !command.starts_with("PATCH ") && command != "POST /policies" {
        return vec![];
    }
    let sent: Value = serde_json::from_str(body).unwrap_or_default();
    let (Some(sent), Some(data)) = (sent.as_object(), v["data"].as_object()) else {
        return vec![];
    };
    // A draft holds the changed fields in a `data` of its own.
    let holds =
        |k: &String| data.contains_key(k) || data.get("data").is_some_and(|d| !d[k].is_null());
    let missing = sent.keys().filter(|k| !holds(k));
    missing.cloned().collect()
}

/// Is it a refusal of the password, token or code of the example? Those are nobody's.
fn made_up_secret(status: u16, v: &Value) -> bool {
    let fields = v["errors"].as_array().into_iter().flatten();
    let mut fields = fields.filter_map(|e| e["field"].as_str());
    let password = fields.any(|f| f == "password" || f == "current_password");
    status == 401 || (status == 400 && password)
}

#[tokio::test]
async fn the_server_carries_out_every_example_of_the_reference() {
    with_env(true, |env| async move {
        let mut all = commands();
        assert!(all.len() >= 132, "only {} commands", all.len());
        all.sort_by_key(turn);
        // The first article of the demo has versions, so it stands for the item 42.
        let mut made = BTreeMap::from([("/items/articles".to_string(), "1".to_string())]);
        let with_file = common::app(&env);
        let mut wrong = vec![];
        for command in all {
            let name = written(&command.method, &command.uri);
            let uri = existing(&command.uri, &made);
            // Each request signs in again, since one before may have ended the session,
            // to a server of its own, which counts no attempts yet; the bytes of the file are with the server that took them.
            let app = if uri.starts_with("/files") || uri.starts_with("/assets/") {
                with_file.clone()
            } else {
                common::app(&env)
            };
            let (status, v, ignored) = answered(&app, &command, &uri).await;
            let id = &v["data"]["id"];
            if command.method == "POST" && !id.is_null() {
                let id = id.as_str().map_or(id.to_string(), String::from);
                if uri == "/files" {
                    made.insert("/assets".into(), id.clone());
                }
                made.entry(uri.clone()).or_insert(id);
            }
            if !carried_out(&name, status, &v) || !ignored.is_empty() {
                wrong.push(format!("{name} {uri}: {status} {ignored:?} {v}"));
            }
        }
        assert!(wrong.is_empty(), "{}", wrong.join("\n"));
    })
    .await;
}

#[tokio::test]
async fn every_request_of_the_page_on_queries_is_answered() {
    with_env(true, |env| async move {
        let (app, admin) = common::as_admin(&env).await;
        let page = fs::read_to_string(repository().join("docs/queries.md")).unwrap();
        let names = |path: &str| -> Vec<&Value> {
            let all = common::DOC.doc()["paths"][path]["get"]["parameters"].as_array();
            let query = all.into_iter().flatten().filter(|p| p["in"] == "query");
            query.map(|p| &p["name"]).collect()
        };
        let (of_items, of_files) = (names("/items/{collection}"), names("/files"));
        assert_eq!(of_items, of_files, "the page says that both take the same");
        assert!(of_files.iter().any(|n| *n == "after"), "{of_files:?}");
        let requests: Vec<&str> = page
            .lines()
            .filter_map(|l| l.strip_prefix("GET "))
            .collect();
        assert!(requests.len() >= 15, "only {} requests", requests.len());
        for request in requests {
            let (path, query) = request.split_once('?').unwrap();
            let uri = format!("{path}?{}", encoded(query));
            let (status, v) = common::send(&app, "GET", &uri, Some(&admin), "").await;
            assert_eq!(status, 200, "{request}: {v}");
        }
        for mistake in [
            "filter[status][_like]=a",
            "limit=many",
            "after=start&page=2",
            "limit=1&limit=2",
        ] {
            let uri = format!("/items/articles?{}", encoded(mistake));
            let (status, v) = common::send(&app, "GET", &uri, Some(&admin), "").await;
            let said = (status, v["code"].as_str().unwrap_or_default());
            assert_eq!(said, (400, "INVALID_QUERY_PARAMETER"), "{mistake}: {v}");
        }
    })
    .await;
}
