//! The table of deprecated routes and the OpenAPI document agree, and every route the document marks `deprecated` answers
//! with the `Deprecation` and `Sunset` headers through the real API router (issue #272).
//!
//! The closest test, `openapi_golden.rs`, compares the text of the document with the golden file; it sends no request, so it
//! cannot show which headers an answer carries. This file sends one request per deprecated route through the real routes
//! (`http::routes::routes()`, nested per domain as served), so a row whose path is the document's but not the pattern the
//! real router matches is found: that route sends no headers. A test copy of the document marks one route `deprecated`, so
//! the check runs over a real entry even while the table is empty (issue #670).

use axum::body::Body;
use axum::http::Request;
use axum::Router;
use headla_api::http::deprecated::{Deprecation, DEPRECATED};
use headla_api::http::middleware::announce;
use headla_api::{ApiDoc, AppState, Edge};
use headla_testkit::{with_env, Env};
use serde_json::Value;
use std::sync::Arc;
use tower::ServiceExt;
use utoipa::OpenApi;

const METHODS: [&str; 5] = ["get", "post", "put", "patch", "delete"];

fn document() -> Value {
    serde_json::to_value(ApiDoc::openapi()).unwrap_or_default()
}

/// Every operation the document marks `deprecated`, as (`GET`, `/path/{param}`), sorted.
fn deprecated_in(doc: &Value) -> Vec<(String, String)> {
    let mut out = vec![];
    for (path, item) in doc["paths"].as_object().into_iter().flatten() {
        for m in METHODS
            .into_iter()
            .filter(|m| item[m]["deprecated"] == true)
        {
            out.push((m.to_uppercase(), path.clone()));
        }
    }
    out.sort();
    out
}

/// The path with every parameter filled in.
fn concrete(path: &str) -> String {
    path.split('/')
        .map(|s| if s.starts_with('{') { "x" } else { s })
        .collect::<Vec<_>>()
        .join("/")
}

fn state(env: &Env) -> AppState {
    let services = Arc::new(env.offline_services());
    let edge = Edge::standard(&services);
    AppState { services, edge }
}

/// The real API router, with every layer and the real table.
fn real_router(env: &Env) -> Router {
    headla_api::router(state(env), Router::new())
}

/// The real API routes with the deprecation layer over `table` instead of the real table, to plant rows.
fn real_routes_over(env: &Env, table: &'static [Deprecation]) -> Router {
    headla_api::http::routes::routes()
        .layer(axum::middleware::from_fn(move |req, next| {
            announce(table, req, next)
        }))
        .with_state(state(env))
}

/// Which of `Deprecation` and `Sunset` the answer of `app` to `m path` carries; `None` when no request can be built. The
/// status does not matter: the real handlers may refuse a request without a sign-in, and that answer must carry them too.
/// Not checked against the OpenAPI document on purpose: only the headers are read, never the body.
async fn headers(app: &Router, m: &str, path: &str) -> Option<(bool, bool)> {
    let req = Request::builder().method(m).uri(concrete(path));
    let req = req.body(Body::empty()).ok()?;
    let r = match app.clone().oneshot(req).await {
        Ok(r) => r,
        Err(never) => match never {},
    };
    let has = |n: &str| r.headers().get(n).is_some();
    Some((has("deprecation"), has("sunset")))
}

/// The routes of `routes` whose answer from `app` lacks one of the two headers.
async fn silent(app: &Router, routes: &[(String, String)]) -> Vec<String> {
    let mut out = vec![];
    for (m, path) in routes {
        if headers(app, m, path).await != Some((true, true)) {
            out.push(format!("{m} {path}"));
        }
    }
    out
}

fn route(m: &str, path: &str) -> Vec<(String, String)> {
    vec![(m.to_string(), path.to_string())]
}

#[tokio::test]
async fn every_route_the_document_marks_deprecated_sends_both_headers() {
    with_env(false, |env| async move {
        let routes = deprecated_in(&document());
        assert_eq!(
            silent(&real_router(&env), &routes).await,
            Vec::<String>::new()
        );
    })
    .await;
}

/// A test copy of the real document with the operation `method` of `path` marked `deprecated`.
fn marked_copy(method: &str, path: &str) -> Value {
    let mut doc = document();
    assert!(
        doc["paths"][path][method].is_object(),
        "{method} {path} is not in the document"
    );
    doc["paths"][path][method]["deprecated"] = Value::Bool(true);
    doc
}

/// A table with one row for `GET /server/ping`.
const PING: &[Deprecation] = &[Deprecation {
    method: "GET",
    path: "/server/ping",
    since: 1_767_225_600,
    sunset: 1_798_761_599,
}];

#[tokio::test]
async fn a_route_deprecated_only_in_the_document_is_found() {
    // A test copy of the document marks `GET /server/ping` deprecated (issue #670). Without a row in the table the check
    // above must report it; with a row it sends both headers, and another route sends neither.
    with_env(false, |env| async move {
        let marked = deprecated_in(&marked_copy("get", "/server/ping"));
        assert_eq!(marked, route("GET", "/server/ping"));
        let found = silent(&real_router(&env), &marked).await;
        assert_eq!(found, vec!["GET /server/ping"]);
        let app = real_routes_over(&env, PING);
        assert_eq!(silent(&app, &marked).await, Vec::<String>::new());
        let other = headers(&app, "GET", "/server/health").await;
        assert_eq!(other, Some((false, false)), "a route without a row");
    })
    .await;
}

const PLANTED: &[Deprecation] = &[
    // The real route is `/users/{id}`: this row names the right path with another parameter name.
    Deprecation {
        method: "GET",
        path: "/users/{user}",
        since: 1_767_225_600,
        sunset: 1_798_761_599,
    },
    // The real pattern of a route nested under `/users`: the positive control.
    Deprecation {
        method: "GET",
        path: "/users/{id}/sessions",
        since: 1_767_225_600,
        sunset: 1_798_761_599,
    },
];

#[tokio::test]
async fn a_row_that_differs_from_the_real_route_pattern_is_found() {
    with_env(false, |env| async move {
        let app = real_routes_over(&env, PLANTED);
        let found = silent(&app, &route("GET", "/users/{user}")).await;
        assert_eq!(
            found,
            vec!["GET /users/{user}"],
            "a parameter name the router does not use"
        );
        let found = silent(&app, &route("GET", "/users/{id}/sessions")).await;
        assert_eq!(
            found,
            Vec::<String>::new(),
            "the real nested pattern sends both headers"
        );
    })
    .await;
}

#[test]
fn the_document_and_the_table_name_the_same_routes() {
    let mut table: Vec<(String, String)> = DEPRECATED
        .iter()
        .map(|d| (d.method.to_string(), d.path.to_string()))
        .collect();
    table.sort();
    assert_eq!(deprecated_in(&document()), table);
}

#[test]
fn every_deprecated_route_describes_both_headers_on_every_answer() {
    let doc = document();
    for (m, path) in deprecated_in(&doc) {
        let answers = &doc["paths"][&path][m.to_lowercase()]["responses"];
        for (status, answer) in answers.as_object().into_iter().flatten() {
            for name in ["Deprecation", "Sunset"] {
                assert!(
                    answer["headers"][name].is_object(),
                    "{m} {path}: answer {status} does not describe {name}"
                );
            }
        }
    }
}
