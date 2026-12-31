//! The routes of the server, and the service that answers a request with them.

use crate::web;
use axum::extract::Request;
use axum::Router;
use headla_api::http::middleware::trim_trailing_slash;
use headla_api::{AppState, Edge};
use headla_services::Services;
use std::sync::Arc;

/// Every route: the REST API and the web admin at `/admin`, with no trusted proxy, the
/// default rate limits and every website allowed to read the API.
pub fn app(services: Arc<Services>) -> Router {
    let edge = Edge::standard(&services);
    app_with(services, edge)
}

/// Every route, with the edge settings (trusted proxies, rate limits, allowed websites) of a started server.
pub fn app_with(services: Arc<Services>, edge: Edge) -> Router {
    headla_api::router(AppState { services, edge }, web::routes())
}

/// The app as a service that also accepts a trailing slash (`/items/articles/`).
pub type AppService = tower::util::MapRequest<Router, fn(Request) -> Request>;

pub fn service(services: Arc<Services>) -> AppService {
    tower::ServiceExt::map_request(app(services), trim_trailing_slash as fn(Request) -> Request)
}

/// [`service`] with the edge settings of a started server.
pub fn service_with(services: Arc<Services>, edge: Edge) -> AppService {
    tower::ServiceExt::map_request(
        app_with(services, edge),
        trim_trailing_slash as fn(Request) -> Request,
    )
}
