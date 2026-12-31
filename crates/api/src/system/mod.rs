//! The system domain over HTTP: the API root and `/server/*` (ping, health, info, the OpenAPI document, security events).

pub mod handlers;

use crate::http::state::AppState;
use axum::routing::get;
use axum::Router;

/// `/` and `/server`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/", get(handlers::root))
        .nest("/server", handlers::server())
}
