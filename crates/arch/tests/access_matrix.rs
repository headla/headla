//! Every route of the API has a line in the access table (issue #1375). The closest test is `every_handler_describes_what_it_reads` in
//! `openapi_inputs.rs`, which reads the same OpenAPI document; it is about what a handler reads, and this about who may call it.

use headla_arch::access_matrix::{open_problems, problems, untraced_faults};
use headla_arch::source_scan::root;
use serde_json::{json, Value};

fn read(path: &str) -> String {
    std::fs::read_to_string(root().join(path)).unwrap_or_default()
}

#[test]
fn every_route_has_a_line_in_the_access_table() {
    let doc = read("crates/api/tests/openapi.golden.json");
    let doc: Value = serde_json::from_str(&doc).unwrap_or_default();
    assert!(doc["paths"].as_object().is_some_and(|p| p.len() >= 78));
    let table = read("crates/server/tests/access_matrix.table");
    assert_eq!(problems(&doc, &table), Vec::<String>::new());
    assert_eq!(untraced_faults(&table), Vec::<String>::new());
}

// The closest test is the one above; it compares the table with the routes, and this one with the page a person reads (issue #1440).
#[test]
fn the_page_of_the_access_rules_names_every_route_that_is_open_to_everyone() {
    let doc: Value =
        serde_json::from_str(&read("crates/api/tests/openapi.golden.json")).unwrap_or_default();
    let table = read("crates/server/tests/access_matrix.table");
    let page = read("docs/security/sessions-and-authorization.md");
    assert_eq!(open_problems(&doc, &table, &page), Vec::<String>::new());
    let settings = page.lines().find(|l| l.starts_with("| `headla:settings`"));
    assert!(settings.is_some_and(|l| !l.contains("health")));
}

#[test]
fn a_planted_route_without_a_line_and_a_line_without_a_route_are_found() {
    let doc = json!({"paths": {"/a/{id}": {"get": {}, "delete": {}, "parameters": []}, "/b": {"post": {}}}});
    let whole =
        "# GET /comment\n\nGET /a/{id} | 200\nDELETE /a/{id} | 403 | /a/1\nPOST /b | 403 || {}\n";
    assert_eq!(problems(&doc, whole), Vec::<String>::new());
    let table = "GET /a/{id} | 200\nPOST /b | 403\nPUT /b | 403\n";
    assert_eq!(
        problems(&doc, table),
        [
            "DELETE /a/{id}: the access table does not say who may call it",
            "PUT /b: the access table names a route the API does not have"
        ]
    );
}

#[test]
fn a_known_fault_without_the_number_of_its_issue_is_found() {
    let named = "# Reading, a known fault (issue #12).\nGET /a | 403(404) 200\nGET /b | 200 200\n";
    assert_eq!(untraced_faults(named), Vec::<String>::new());
    // The number of another issue, or of the group before, says nothing about this fault, and brackets of an address or a body are none.
    let table = format!(
        "{named}\n# Changing (issue #12), a known\n# fault (issue #).\nPUT /a | 403(404) 200\nPUT /b | 200 200 | /b(1) | {{\"x\": \"(\"}}\n"
    );
    assert_eq!(
        untraced_faults(&table),
        ["PUT /a: the comment above does not say \"known fault (issue #<number>)\""]
    );
    let wrapped = "# A known\n# fault (issue #7).\nGET /a | 403(404)\n";
    assert_eq!(untraced_faults(wrapped), Vec::<String>::new());
}

#[test]
fn a_public_route_the_page_does_not_name_and_a_guarded_one_it_calls_public_are_found() {
    // `GET /a` reads the caller and shows everyone something; `POST /b` and `PUT /e` read no caller; `GET /c` is guarded.
    let sign_in = json!([{"bearer": []}]);
    let doc = json!({"paths": {
        "/a": {"get": {"security": sign_in}}, "/b": {"post": {}},
        "/c": {"get": {"security": sign_in}}, "/e": {"put": {}, "parameters": []}
    }});
    let table = "# Who may call what\n\n# Open to everyone: these.\nGET /a | 200\nPOST /b | 200 | | {}\n\n# Closed\nPUT /e | 409\n\n# Guarded\nGET /c | 403\n";
    let page = "Intro `GET /c`.\n\n**Open to everyone**: `GET /a` and\n`POST /b`, never `headla:x`; `PUT /e` once.\n\nMore `GET /d`.\n";
    assert_eq!(open_problems(&doc, table, page), Vec::<String>::new());
    // A route that asks nobody who they are is open to everyone, whatever group its line stands in.
    assert_eq!(
        open_problems(&doc, table, "**Open to everyone**: `GET /c`."),
        [
            "GET /a: the page does not say that it is open to everyone",
            "POST /b: the page does not say that it is open to everyone",
            "PUT /e: the page does not say that it is open to everyone",
            "GET /c: the page calls it open to everyone, the API and the access table do not"
        ]
    );
    // A page or a table that lost its list passes nothing.
    let lost = ["the page has no list of the routes open to everyone"];
    assert_eq!(open_problems(&doc, table, "GET /a")[..1], lost);
    let lost = ["the access table has no group \"Open to everyone\""];
    let guarded = "# Guarded\nGET /c | 403\n";
    assert_eq!(open_problems(&doc, guarded, page)[..1], lost);
}
