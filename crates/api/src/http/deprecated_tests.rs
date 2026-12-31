//! The table of deprecated routes: the header values, which requests a row covers, and how the OpenAPI document describes it
//! (issue #272). No earlier test covers deprecation; the nearest, `middleware::headers` tests, check fixed security headers
//! on every answer and have no table of routes to extend.

use super::*;
use crate::ApiDoc;
use axum::http::Method;
use utoipa::OpenApi;

const OLD: Deprecation = Deprecation {
    method: "GET",
    path: "/server/ping",
    since: 1_767_225_600,
    sunset: 1_798_761_599,
};

const TABLE: &[Deprecation] = &[
    OLD,
    Deprecation {
        method: "DELETE",
        path: "/items/{collection}/{id}",
        since: 951_782_400,
        sunset: 4_102_444_800,
    },
];

#[test]
fn the_deprecation_header_is_the_unix_time_after_an_at_sign() {
    assert_eq!(OLD.deprecation_value(), "@1767225600");
}

#[test]
fn the_sunset_header_is_an_http_date_in_gmt() {
    // Expected values from `date -u -r <unix time>`.
    assert_eq!(OLD.sunset_value(), "Thu, 31 Dec 2026 23:59:59 GMT");
    assert_eq!(http_date(1_767_225_600), "Thu, 01 Jan 2026 00:00:00 GMT");
    assert_eq!(http_date(951_782_400), "Tue, 29 Feb 2000 00:00:00 GMT");
    assert_eq!(http_date(4_102_444_800), "Fri, 01 Jan 2100 00:00:00 GMT");
    assert_eq!(http_date(0), "Thu, 01 Jan 1970 00:00:00 GMT");
}

#[test]
fn a_row_covers_its_method_and_its_head_on_its_own_matched_route() {
    let at = |m: Method, p: &str| find(TABLE, &m, p).map(|d| d.path);
    assert_eq!(at(Method::GET, "/server/ping"), Some("/server/ping"));
    assert_eq!(at(Method::HEAD, "/server/ping"), Some("/server/ping"));
    let item = Some("/items/{collection}/{id}");
    assert_eq!(at(Method::DELETE, "/items/{collection}/{id}"), item);
}

#[test]
fn a_row_does_not_cover_another_method_or_another_route() {
    let at = |m: Method, p: &str| find(TABLE, &m, p).is_some();
    assert!(!at(Method::POST, "/server/ping"));
    assert!(!at(Method::GET, "/server/info"));
    assert!(!at(Method::GET, "/server/ping/more"));
    assert!(!at(Method::GET, "/server"));
    assert!(
        !at(Method::HEAD, "/items/{collection}/{id}"),
        "HEAD stands for GET only"
    );
    assert!(!at(Method::DELETE, "/items/{collection}"));
    assert!(!at(Method::DELETE, "/items/{collection}/"));
    assert!(!at(Method::DELETE, "/files/{collection}/{id}"));
    assert!(
        !at(Method::DELETE, "/items/{collection}/me"),
        "a fixed route beside the parameter route is another route"
    );
    assert!(
        !at(Method::DELETE, "/items/articles/7"),
        "the raw path is never compared, only the matched route"
    );
}

#[test]
fn the_document_marks_a_row_deprecated_and_describes_both_headers_on_every_answer() {
    let mut doc = ApiDoc::openapi();
    describe(&mut doc, &[OLD]);
    let v = serde_json::to_value(&doc).unwrap_or_default();
    let op = &v["paths"]["/server/ping"]["get"];
    assert_eq!(op["deprecated"], true);
    let answers = op["responses"].as_object().cloned().unwrap_or_default();
    assert!(!answers.is_empty());
    for (status, answer) in answers {
        for name in ["Deprecation", "Sunset"] {
            let header = &answer["headers"][name];
            assert_eq!(header["schema"]["type"], "string", "{status} {name}");
            let words = header["description"].as_str().unwrap_or("");
            assert!(!words.is_empty(), "{status} {name} is described");
        }
    }
    let sunset = &v["paths"]["/server/ping"]["get"]["responses"]["200"]["headers"]["Sunset"];
    assert_eq!(sunset["example"], "Thu, 31 Dec 2026 23:59:59 GMT");
}

#[test]
fn the_document_leaves_every_other_route_alone() {
    let plain = serde_json::to_value(ApiDoc::openapi()).unwrap_or_default();
    let mut doc = ApiDoc::openapi();
    describe(&mut doc, &[OLD]);
    let mut marked = serde_json::to_value(&doc).unwrap_or_default();
    marked["paths"]["/server/ping"] = plain["paths"]["/server/ping"].clone();
    assert_eq!(marked, plain);
}

#[test]
fn every_row_of_the_real_table_ends_after_it_starts_and_names_a_method() {
    for row in DEPRECATED {
        assert!(row.since < row.sunset, "{} {}", row.method, row.path);
        assert!(
            ["GET", "POST", "PUT", "PATCH", "DELETE"].contains(&row.method),
            "{}",
            row.method
        );
    }
}

/// A small document with one path that answers all five methods; each operation's id is its method in small letters.
fn five_methods() -> utoipa::openapi::OpenApi {
    let op = |id: &str| serde_json::json!({ "operationId": id, "responses": { "200": { "description": "ok" } } });
    let item = serde_json::json!({
        "get": op("get"), "post": op("post"), "put": op("put"), "patch": op("patch"), "delete": op("delete")
    });
    let doc = serde_json::json!({
        "openapi": "3.1.0",
        "info": { "title": "test", "version": "1" },
        "paths": { "/things/{id}": item, "/other": { "get": op("other") } }
    });
    serde_json::from_value(doc).unwrap_or_default()
}

// Closest test: `the_document_marks_a_row_deprecated_and_describes_both_headers_on_every_answer`. It runs on the
// real document, where `/server/ping` has only GET, so it cannot reach the other four methods.
#[test]
fn each_method_in_capitals_finds_its_own_operation_and_nothing_else_does() {
    let mut doc = five_methods();
    let item = doc.paths.paths.get_mut("/things/{id}");
    let Some(item) = item else {
        panic!("the test document has /things/{{id}}")
    };
    let id = |item: &mut PathItem, m: &str| operation(item, m).and_then(|o| o.operation_id.clone());
    assert_eq!(id(item, "GET").as_deref(), Some("get"));
    assert_eq!(id(item, "POST").as_deref(), Some("post"));
    assert_eq!(id(item, "PUT").as_deref(), Some("put"));
    assert_eq!(id(item, "PATCH").as_deref(), Some("patch"));
    assert_eq!(id(item, "DELETE").as_deref(), Some("delete"));
    assert_eq!(id(item, "HEAD"), None, "HEAD has no row of its own");
    assert_eq!(
        id(item, "post"),
        None,
        "the table writes methods in capitals"
    );
}

#[test]
fn a_route_marked_in_a_small_document_is_deprecated_and_its_neighbours_are_not() {
    let mut doc = five_methods();
    let row = |method| Deprecation { method, ..OLD };
    let rows: Vec<_> = ["POST", "PATCH"]
        .map(row)
        .map(|r| Deprecation {
            path: "/things/{id}",
            ..r
        })
        .into();
    describe(&mut doc, &rows);
    let v = serde_json::to_value(&doc).unwrap_or_default();
    let item = &v["paths"]["/things/{id}"];
    for (method, marked) in [
        ("get", false),
        ("post", true),
        ("put", false),
        ("patch", true),
        ("delete", false),
    ] {
        assert_eq!(item[method]["deprecated"] == true, marked, "{method}");
        let headers = &item[method]["responses"]["200"]["headers"];
        assert_eq!(
            headers["Deprecation"]["example"] == "@1767225600",
            marked,
            "{method}"
        );
        let sunset = headers["Sunset"]["description"].as_str().unwrap_or("");
        assert_eq!(
            sunset == "When the route may be removed (RFC 8594).",
            marked,
            "{method}"
        );
    }
    assert_eq!(
        v["paths"]["/other"]["get"]["deprecated"],
        serde_json::Value::Null
    );
}
