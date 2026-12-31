//! The auth domain over HTTP: sign-in and refresh, the signed-in person's own account (credentials, sessions,
//! two-factor, email change), first-run setup and API tokens. `handlers/` has the routes, `dto/` the bodies.

pub mod dto;
pub mod handlers;

use crate::http::extract::few_fields;
use crate::http::state::AppState;
use axum::middleware::map_request;
use axum::Router;

/// `/auth`, `/setup` and `/tokens`. A visitor may call the first two, whose bodies have a few fields each.
pub fn routes() -> Router<AppState> {
    Router::new()
        .nest("/auth", handlers::sign_in::routes())
        .nest("/setup", handlers::setup::routes())
        .layer(map_request(few_fields))
        .nest("/tokens", handlers::tokens::routes())
}
