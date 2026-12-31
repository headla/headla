//! The settings domain over HTTP: read and change the settings, and send a test email.

pub mod dto;
pub mod handlers;

use crate::http::state::AppState;
use axum::Router;

/// `/settings`.
pub fn routes() -> Router<AppState> {
    Router::new().nest("/settings", handlers::routes())
}
