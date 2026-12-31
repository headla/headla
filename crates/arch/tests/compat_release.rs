//! The API compatibility gate over the real tree (issue #241): the OpenAPI document of this branch, `crates/api/tests/openapi.golden.json`,
//! against the one of the last release, `release/openapi.json`. What only adds passes; a removed route or field fails unless the change
//! is listed in `release/breaking.txt` for a major version. The gate is also shown on test branches made from the real document:
//! one that removes a route and a field fails, one that adds a route passes. The gate also refuses a document whose
//! `deprecated` routes differ from the table `DEPRECATED` (issue #670).

use headla_arch::compat::deprecations::{disagreements, TABLE};
use headla_arch::compat::openapi::breaking;
use headla_arch::compat::policy::{listed, problems};
use headla_arch::compat::workspace_version;
use headla_arch::source_scan::root;
use serde_json::{json, Value};
use std::fs;

fn read(path: &str) -> String {
    fs::read_to_string(root().join(path)).unwrap_or_default()
}

fn document(path: &str) -> Value {
    serde_json::from_str(&read(path)).unwrap_or(Value::Null)
}

fn release_version() -> String {
    read("release/version.txt").trim().to_string()
}

/// What the gate says about `new` against the document of the last release, with the real table of deprecated routes.
fn gate(new: &Value) -> Vec<String> {
    gate_over(new, &read(TABLE))
}

/// What the gate says about `new`, with `table` as the source text of the table of deprecated routes.
fn gate_over(new: &Value, table: &str) -> Vec<String> {
    let found = breaking(&document("release/openapi.json"), new);
    let allowed = listed(&read("release/breaking.txt"));
    let mut said = problems(
        &found,
        &allowed,
        &release_version(),
        &workspace_version(&read("Cargo.toml")),
    );
    said.extend(disagreements(new, table));
    said
}

#[test]
fn the_api_of_this_branch_only_adds_to_the_last_release() {
    let now = document("crates/api/tests/openapi.golden.json");
    assert!(
        now["paths"].is_object(),
        "the golden OpenAPI document is missing"
    );
    assert_eq!(gate(&now), Vec::<String>::new());
}

#[test]
fn the_release_files_are_there() {
    assert!(document("release/openapi.json")["paths"]
        .as_object()
        .is_some_and(|p| p.len() >= 20));
    assert!(
        release_version().split('.').count() == 3,
        "release/version.txt holds the version of the last release"
    );
    assert!(workspace_version(&read("Cargo.toml")).split('.').count() == 3);
}

#[test]
fn a_test_branch_that_adds_a_route_passes() {
    let mut branch = document("crates/api/tests/openapi.golden.json");
    branch["paths"]["/things"] = json!({"get": {"responses": {"200": {"description": "Things"}}}});
    branch["paths"]["/things/{id}"] = json!({"get": {"parameters": [{"name": "id", "in": "path", "required": true, "schema": {"type": "string"}}],
        "responses": {"200": {"description": "A thing"}}}});
    assert_eq!(gate(&branch), Vec::<String>::new());
}

#[test]
fn a_test_branch_that_removes_a_route_fails() {
    let mut branch = document("crates/api/tests/openapi.golden.json");
    let paths = branch["paths"].as_object_mut().expect("paths");
    let (path, _) = paths
        .iter()
        .next()
        .map(|(k, v)| (k.clone(), v.clone()))
        .expect("a route");
    paths.remove(&path);
    let said = gate(&branch);
    assert!(said.iter().any(|s| s.contains("removed route")), "{said:?}");
}

#[test]
fn a_test_branch_that_removes_a_field_from_an_answer_fails() {
    // The document of the release describes the answer of one route; the branch answers it without a field.
    let answer = |fields: Value| json!({"200": {"description": "Roles", "content": {"application/json": {"schema": {"type": "object", "properties": fields}}}}});
    let mut release = document("release/openapi.json");
    release["paths"]["/roles"]["get"]["responses"] =
        answer(json!({"id": {"type": "string"}, "name": {"type": "string"}}));
    let mut branch = document("release/openapi.json");
    branch["paths"]["/roles"]["get"]["responses"] = answer(json!({"id": {"type": "string"}}));
    let said: Vec<String> = breaking(&release, &branch)
        .into_iter()
        .map(|b| b.what)
        .collect();
    assert_eq!(said.len(), 1, "{said:?}");
    assert!(
        said[0].contains("GET /roles") && said[0].ends_with(".name was removed"),
        "{said:?}"
    );
    let mut more = document("release/openapi.json");
    more["paths"]["/roles"]["get"]["responses"] = answer(
        json!({"id": {"type": "string"}, "name": {"type": "string"}, "colour": {"type": "string"}}),
    );
    assert!(breaking(&release, &more).is_empty());
}

#[test]
fn a_listed_break_of_the_real_document_passes_only_in_a_major_version() {
    let mut branch = document("crates/api/tests/openapi.golden.json");
    let paths = branch["paths"].as_object_mut().expect("paths");
    let path = paths.keys().next().cloned().expect("a route");
    paths.remove(&path);
    let found = breaking(&document("release/openapi.json"), &branch);
    let allowed: Vec<String> = found.iter().map(|b| b.what.clone()).collect();
    let version = release_version();
    let now = workspace_version(&read("Cargo.toml"));
    assert!(
        !problems(&found, &allowed, &version, &now).is_empty(),
        "this branch is not a major version"
    );
}

/// Issue #1560. Closest test: `a_test_branch_that_removes_a_route_fails`, which compares with the real release; that one may still hold the
/// handler names of before issue #1531, so this test takes the document of this branch as the release.
#[test]
fn a_changed_operation_id_fails_unless_it_is_listed_for_a_major_version() {
    let release = document("crates/api/tests/openapi.golden.json");
    let with_id = |id: Value| {
        let mut doc = release.clone();
        doc["paths"]["/roles/{id}"]["get"]["operationId"] = id;
        doc["paths"]["/things"] = json!({"get": {"operationId": "things_list", "responses": {}}});
        doc
    };
    let unchanged = with_id(json!("roles_by_id_read"));
    assert_eq!(
        breaking(&release, &unchanged),
        [],
        "an added route is no change"
    );
    let found = breaking(&release, &with_id(json!("role_read")));
    let line = "GET /roles/{}: the operationId changed from roles_by_id_read to role_read";
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].what, line);
    assert_eq!(problems(&found, &[], "1.4.0", "2.0.0").len(), 1);
    let allowed = [line.to_string()];
    assert_eq!(problems(&found, &allowed, "1.4.0", "1.5.0").len(), 1);
    assert_eq!(
        problems(&found, &allowed, "1.4.0", "2.0.0"),
        Vec::<String>::new()
    );
    let gone = breaking(&release, &with_id(Value::Null));
    assert_eq!(gone.len(), 1, "{gone:?}");
    assert_eq!(
        gone[0].what,
        "GET /roles/{}: the operationId roles_by_id_read was removed"
    );
    assert_eq!(breaking(&with_id(Value::Null), &unchanged), []);
    // A release with the handler names of before issue #1531, where one name stands at many routes, promised no IDs.
    let mut handlers = with_id(json!("read"));
    handlers["paths"]["/things"]["get"]["operationId"] = json!("read");
    assert_eq!(breaking(&handlers, &unchanged), []);
}

/// A table of deprecated routes as its source file writes it, with one row for `GET /server/ping`.
const PING_TABLE: &str = r#"
pub const DEPRECATED: &[Deprecation] = &[
    Deprecation {
        method: "GET",
        path: "/server/ping",
        since: 1_767_225_600,
        sunset: 1_798_761_599,
    },
];
"#;

/// The real document with `GET /server/ping` marked `deprecated`.
fn ping_marked() -> Value {
    let mut branch = document("crates/api/tests/openapi.golden.json");
    branch["paths"]["/server/ping"]["get"]["deprecated"] = json!(true);
    branch
}

fn names_ping(said: &[String]) -> bool {
    said.iter().any(|s| s.contains("GET /server/ping"))
}

// Closest test: `a_test_branch_that_removes_a_route_fails`, which plants a change in the document only; these plant a
// row in the table text as well, which that test does not take, so they are new tests.
#[test]
fn a_table_row_the_document_does_not_mark_fails_the_gate() {
    let said = gate_over(
        &document("crates/api/tests/openapi.golden.json"),
        PING_TABLE,
    );
    assert!(names_ping(&said), "{said:?}");
}

#[test]
fn a_route_the_document_marks_without_a_table_row_fails_the_gate() {
    let said = gate(&ping_marked());
    assert!(names_ping(&said), "{said:?}");
}

#[test]
fn a_route_in_the_table_and_marked_in_the_document_passes_the_agreement() {
    assert_eq!(
        disagreements(&ping_marked(), PING_TABLE),
        Vec::<String>::new()
    );
}

#[test]
fn a_table_that_cannot_be_read_fails_the_gate() {
    let said = disagreements(&document("crates/api/tests/openapi.golden.json"), "");
    assert_eq!(said.len(), 1, "{said:?}");
    // A row whose method or path is not a plain string literal cannot be compared, so the gate names it instead of
    // dropping it; the readable row next to it still agrees with the document.
    let unreadable = PING_TABLE.replace(
        "];",
        "    Deprecation {\n        method: \"GET\",\n        path: PING_PATH,\n        since: 1,\n        sunset: 2,\n    },\n    Deprecation {\n        method: concat!(\"G\", \"ET\"),\n        path: \"/server/health\",\n        since: 1,\n        sunset: 2,\n    },\n];",
    );
    let said = disagreements(&ping_marked(), &unreadable);
    assert_eq!(said.len(), 2, "{said:?}");
    assert!(said[0].contains("PING_PATH"), "{said:?}");
    assert!(said[1].contains("concat!"), "{said:?}");
    assert!(
        said.iter().all(|s| s.contains("cannot be read")),
        "{said:?}"
    );
}

/// The block of `release-baseline.sh` that runs for `--fixture-only`: from its `if` line to the first `fi`.
fn fixture_only_block(script: &str) -> String {
    let start = script
        .find("\"$1\" = \"--fixture-only\"")
        .unwrap_or(script.len());
    let rest = &script[start..];
    rest[..rest.find("\nfi").unwrap_or(rest.len())].to_string()
}

/// Issue #972: after a change to the baseline migration only `release/fixture.sql` is remade. The fixture-only mode of the
/// script runs only the test that writes the fixture, ends before the full run, and that test keeps `release/answers.json`.
/// `release_baseline.rs` runs the script and checks the files it changes.
#[test]
fn the_fixture_only_mode_keeps_the_api_reference() {
    let script = read(".github/scripts/release-baseline.sh");
    let block = fixture_only_block(&script);
    assert!(
        block.contains("--exact bless_the_release_fixture"),
        "release-baseline.sh --fixture-only runs only bless_the_release_fixture:\n{block}"
    );
    assert_eq!(
        block.lines().last().map(str::trim),
        Some("exit 0"),
        "the fixture-only block ends with `exit 0`, so it never falls through to the full run:\n{block}"
    );
    for kept in [
        "openapi",
        "answers.json",
        "version.txt",
        "breaking.txt",
        "cp ",
    ] {
        assert!(
            !block.contains(kept),
            "the fixture-only mode touches {kept}:\n{block}"
        );
    }
    let test = read("crates/server/tests/upgrade.rs");
    let body = test
        .split("async fn bless_the_release_fixture()")
        .nth(1)
        .and_then(|rest| rest.split("\n}").next())
        .unwrap_or_default();
    assert!(
        body.trim() == "{\n    bless(false).await;",
        "bless_the_release_fixture writes the fixture without the answers: {body:?}"
    );
    let guide = read("CONTRIBUTING.md");
    assert!(
        guide.contains("sh .github/scripts/release-baseline.sh --fixture-only"),
        "CONTRIBUTING.md says how to remake only the fixture"
    );
}
