//! The activity domain over HTTP: the activity list.

pub mod dto;
pub mod handlers;

use crate::http::state::AppState;
use axum::Router;

/// `/activity`.
pub fn routes() -> Router<AppState> {
    Router::new().nest("/activity", handlers::routes())
}
