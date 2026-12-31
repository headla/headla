//! The jobs domain over HTTP: the job list, its statistics, retry and cancel.

pub mod dto;
pub mod handlers;

use crate::http::state::AppState;
use axum::Router;

/// `/jobs`.
pub fn routes() -> Router<AppState> {
    Router::new().nest("/jobs", handlers::routes())
}
