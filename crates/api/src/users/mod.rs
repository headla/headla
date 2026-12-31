//! The users domain over HTTP: users, invitations, their sessions and two-factor reset.

pub mod abilities;
pub mod dto;
pub mod handlers;
pub mod preferences;

use crate::http::state::AppState;
use axum::Router;

/// `/users`.
pub fn routes() -> Router<AppState> {
    Router::new().nest("/users", handlers::routes())
}
