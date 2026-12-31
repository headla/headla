//! `AppState`: the services and the edge settings, handed to every controller through axum
//! `State`.

use crate::http::edge::Edge;
use headla_services::Services;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub services: Arc<Services>,
    pub edge: Edge,
}

impl std::fmt::Debug for AppState {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AppState").finish_non_exhaustive()
    }
}
