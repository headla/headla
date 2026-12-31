//! The list of a router names each path with each of its methods. No existing test reads a router's routes: the closest, `http_tests.rs`,
//! is about one request and its answer.

use super::routes_of;
use axum::routing::{any, get, post};
use axum::Router;

async fn fine() {}

#[test]
fn every_method_of_every_path_is_listed_also_of_nested_and_merged_routers() {
    let inner = Router::<()>::new()
        .route("/", get(fine).post(fine))
        .route("/{id}", get(fine).patch(fine).delete(fine).put(fine));
    let limited = post(fine).layer(axum::extract::DefaultBodyLimit::max(10));
    let router = Router::<()>::new()
        .nest("/people", inner)
        .merge(Router::new().route("/upload", limited))
        .fallback(fine);
    let expected = [
        "DELETE /people/{id}",
        "GET /people",
        "GET /people/{id}",
        "PATCH /people/{id}",
        "POST /people",
        "POST /upload",
        "PUT /people/{id}",
    ];
    assert_eq!(routes_of(&router), expected);
    assert_eq!(routes_of(&Router::<()>::new()), Vec::<String>::new());
}

/// A path that answers every method, by a handler or by a service, is in the list under a name no table has.
#[test]
fn a_path_that_answers_every_method_does_not_leave_the_list() {
    let service = tower_service();
    let router = Router::<()>::new()
        .route("/open", any(fine))
        .route_service("/files", service);
    assert_eq!(routes_of(&router), ["ANY /files", "ANY /open"]);
}

fn tower_service() -> axum::routing::MethodRouter {
    axum::routing::any_service(get(fine))
}
