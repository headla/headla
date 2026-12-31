//! The automations domain over HTTP: webhooks (list, make, change, delete, renew the key, send a test, the deliveries).

pub mod dto;
pub mod handlers;

use crate::http::state::AppState;
use axum::Router;

/// `/webhooks`.
pub fn routes() -> Router<AppState> {
    Router::new().nest("/webhooks", handlers::routes())
}
