//! Every route of the API checks access for every kind of caller (issue #1375; OWASP ASVS 5.0.0 V8.2.1 and V8.3.1), through the real app
//! and PostgreSQL. The routes come from the router itself, what each caller gets from `access_matrix.table`.
//!
//! Closest existing tests: `a_token_is_denied_what_its_role_may_not_do` (`api_tokens.rs`) and `only_those_with_a_grant_see_the_queue`
//! (`jobs.rs`). They cannot be extended: each names the routes of one subject by hand, so a new route is never in them.

mod common;
mod matrix;

use axum::routing::get;
use axum::{Json, Router};
use headla_api::{AppState, Edge};
use headla_testkit::router_list::routes_of;
use headla_testkit::with_env;
use matrix::callers::NAMES;
use matrix::differences;
use matrix::table::{parse, unmatched, Line};
use serde_json::{json, Value};
use std::sync::Arc;

fn lines() -> Vec<Line> {
    let dir = headla_testroot::manifest_dir(env!("CARGO_MANIFEST_DIR"));
    let text = std::fs::read_to_string(dir.join("tests/access_matrix.table")).unwrap();
    parse(&text).unwrap_or_else(|e| panic!("{}", e.join("\n")))
}

/// The callers of each run. A run has an environment of its own, so the three take their time side by side.
const NO_PERSON: [&str; 2] = ["visitor", "API token"];
const DEMO: [&str; 3] = ["author", "editor", "administrator"];
const BY_ROLE_ALONE: [&str; 2] = ["person without grants", "member through a policy"];

/// What the app serves beside the API: the files of the web admin, public because a visitor signs in there. They hold no data of a project. A
/// route that does belongs to the API and to the table, not here.
const PUBLIC_ADMIN: [&str; 3] = ["GET /admin", "GET /admin/", "GET /admin/{*path}"];

/// Every line of the table answers each of `names` as it says.
async fn check(names: &'static [&'static str]) {
    with_env(true, |env| async move {
        let found = differences(&env, &lines(), names, None).await;
        assert!(found.is_empty(), "{}:\n{}", found.len(), found.join("\n"));
    })
    .await;
}

#[test]
fn every_route_of_the_router_has_a_line_and_every_caller_a_run() {
    let (lines, routes) = (lines(), routes_of(&headla_api::http::routes::routes()));
    assert_eq!(unmatched(&lines, &routes), Vec::<String>::new());
    assert_eq!(routes_of(&headla::web::routes()), PUBLIC_ADMIN);
    println!("{} routes, {} callers", routes.len(), NAMES.len());
    let mut run = [&NO_PERSON[..], &DEMO, &BY_ROLE_ALONE].concat();
    let mut all = NAMES.to_vec();
    run.sort_unstable();
    all.sort_unstable();
    assert_eq!(run, all);
}

#[tokio::test]
async fn every_route_answers_a_visitor_and_an_api_token_as_the_access_table_says() {
    check(&NO_PERSON).await;
}

#[tokio::test]
async fn every_route_answers_the_demo_people_as_the_access_table_says() {
    check(&DEMO).await;
}

#[tokio::test]
async fn every_route_answers_people_without_a_grant_of_their_role_as_the_access_table_says() {
    check(&BY_ROLE_ALONE).await;
}

/// A handler that asks nobody who they are.
async fn unchecked() -> Json<Value> {
    Json(json!({"data": "everyone sees this"}))
}

/// A test of the test: a route without an access check, planted beside the API, has no line; and with the line of a route that only the
/// administrator may use, each caller it lets in is named.
#[tokio::test]
async fn a_planted_route_without_an_access_check_fails_the_matrix() {
    let planted = Router::<AppState>::new().route("/planted", get(unchecked));
    let missing = "GET /planted: the table has no line for it";
    let found = unmatched(&lines(), &routes_of(&planted));
    assert_eq!(found.first().map(String::as_str), Some(missing));
    with_env(true, |env| async move {
        let services = Arc::new(env.offline_services());
        let edge = Edge::standard(&services);
        let app = headla_api::router(AppState { services, edge }, planted);
        let line = parse("GET /planted | 403 403 403 200 403 403 403").unwrap();
        let found = differences(&env, &line, &NAMES, Some(&app)).await;
        let refused = NAMES.iter().filter(|n| **n != "administrator");
        let named = refused.map(|n| {
            format!("GET /planted as {n}: the table says 403, the server answered 200 null null")
        });
        assert_eq!(found, named.collect::<Vec<_>>());
    })
    .await;
}

#[test]
fn a_line_that_hides_a_missing_check_is_no_line() {
    let good = "# a comment\n\nPATCH /a/{id} | 403 200 200 200 404 409 303 | /a/<n> | {\"x\": \"a | b\"}\n";
    let read = parse(good).unwrap();
    assert_eq!(read[0].route, "PATCH /a/{id}");
    assert_eq!(read[0].expected, [403, 200, 200, 200, 404, 409, 303]);
    assert_eq!(
        (&*read[0].uri, &*read[0].body),
        ("/a/<n>", "{\"x\": \"a | b\"}")
    );
    assert_eq!(
        parse("GET /a | 200 200 200 200 200 200 200").unwrap()[0].uri,
        "/a"
    );
    // A known fault, where the server refuses with another status than the rule: what it answers is expected.
    let fault = parse("GET /a | 403(404) 404(403) 200 200 200 200 200").unwrap();
    assert_eq!(fault[0].expected, [404, 403, 200, 200, 200, 200, 200]);
    // A 400 or a 401 says that the request was refused for another reason than the caller; and every caller has a cell.
    for cells in [
        "400 200 200 200 200 200 200",
        "401 200 200 200 200 200 200",
        "500 200 200 200 200 200 200",
        "403(200) 200 200 200 200 200 200",
        "200(403) 200 200 200 200 200 200",
        "403(403) 200 200 200 200 200 200",
        "403(404 200 200 200 200 200 200",
        "ok 200 200 200 200 200 200",
        "200 200 200 200 200 200",
        "200 200 200 200 200 200 200 200",
        "",
    ] {
        let found = parse(&format!("GET /a | {cells}")).unwrap_err();
        assert!(found[0].starts_with("GET /a"), "{cells}: {found:?}");
    }
}

#[test]
fn a_route_without_a_line_and_a_line_without_a_route_are_found() {
    let line = |route: &str| parse(&format!("{route} | 200 200 200 200 200 200 200")).unwrap();
    let lines = [line("GET /a"), line("GET /a"), line("GET /gone")].concat();
    let routes = ["GET /a", "POST /a"].map(String::from);
    let twice = "GET /a: the table has more than one line";
    assert_eq!(
        unmatched(&lines, &routes),
        [
            "POST /a: the table has no line for it",
            twice,
            twice,
            "GET /gone: the router has no such route"
        ]
    );
    assert_eq!(unmatched(&lines[..1], &routes[..1]), Vec::<String>::new());
}
