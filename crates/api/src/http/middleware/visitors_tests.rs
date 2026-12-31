//! The list of the routes that sign a person in (issue #1924) against the router itself. The closest test is
//! `the_page_of_the_access_rules_names_every_route_that_is_open_to_everyone` in `crates/arch/tests/access_matrix.rs`, about a page of the docs;
//! it cannot be extended, because that crate cannot name the list. What the list does: `crates/api/tests/visitors.rs`.

use super::*;
use headla_testkit::router_list::routes_of;
use serde_json::Value;
use std::collections::BTreeSet;
use utoipa::OpenApi;

/// The routes that ask nobody who they are and have nothing to do with signing in: a visitor's.
const OF_VISITORS: [&str; 4] = ["/", "/server/health", "/server/openapi", "/server/ping"];

/// The paths of the router whose routes ask nobody who they are, and those with a route that asks. Such a route names no `security` in the
/// document, to which `crates/arch/tests/openapi_inputs.rs` holds each handler.
fn open_and_guarded() -> (BTreeSet<String>, BTreeSet<String>) {
    let doc = serde_json::to_value(crate::ApiDoc::openapi()).unwrap();
    let (mut open, mut guarded) = (BTreeSet::new(), BTreeSet::new());
    for route in routes_of(&crate::http::routes::routes()) {
        let (method, path) = route.split_once(' ').unwrap();
        let described: &Value = &doc["paths"][path][method.to_lowercase()];
        assert!(described.is_object(), "{route} is in the document");
        let paths = match described["security"].is_null() {
            true => &mut open,
            false => &mut guarded,
        };
        paths.insert(path.to_string());
    }
    (open, guarded)
}

#[test]
fn every_route_that_asks_nobody_who_they_are_is_in_the_list_or_a_visitors() {
    let (open, guarded) = open_and_guarded();
    let known = SIGN_IN.iter().chain(&OF_VISITORS);
    let known: BTreeSet<String> = known.map(|p| p.to_string()).collect();
    assert_eq!(open, known, "a new open route: is it needed to sign in?");
    let both: Vec<_> = guarded.iter().filter(|p| signs_in(p)).collect();
    assert_eq!(both, Vec::<&String>::new(), "who asks these is looked up");
}

#[test]
fn a_path_signs_in_when_it_is_one_of_the_list_as_a_whole() {
    for path in [
        "/auth/login",
        "/auth/refresh",
        "/auth/pending",
        "/auth/google/start",
        "/auth/google/callback",
        "/auth/password/forgot",
        "/setup",
    ] {
        assert!(signs_in(path), "{path}");
    }
    for path in [
        "/",
        "/auth",
        "/auth/login/",
        "/auth/login/x",
        "/auth//start",
        "/auth/google/enrol",
        "/auth/google/start/x",
        "/items/setup",
        "/items/articles",
        "/x/auth/login",
    ] {
        assert!(!signs_in(path), "{path}");
    }
}
