//! The search domain over HTTP (issue #29): the project-wide search.

pub mod dto;
pub mod handlers;

use crate::http::state::AppState;
use axum::Router;

/// `/search`.
pub fn routes() -> Router<AppState> {
    Router::new().nest("/search", handlers::routes())
}
