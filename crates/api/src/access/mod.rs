//! The access domain over HTTP: roles, access policies, grants and row policies.

pub mod access_policies;
pub mod dto;
pub mod handlers;

use crate::http::state::AppState;
use axum::Router;

/// `/roles`, `/access-policies`, `/permissions` and `/policies`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .nest("/roles", handlers::roles())
        .nest("/access-policies", access_policies::routes())
        .nest("/permissions", handlers::permissions())
        .nest("/policies", handlers::policies())
}
