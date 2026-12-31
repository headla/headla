//! The items domain over HTTP: read and write the items of a collection, and export them.

pub mod export;
pub mod file_paths;
pub mod handlers;
pub mod listed_words;
pub mod revisions;
pub mod rights;
pub mod system;

use crate::http::state::AppState;
use axum::Router;
use headla_core::{ApiResult, Caller, Key};

/// `/items` and `/export`.
pub fn routes() -> Router<AppState> {
    let items = handlers::routes().merge(revisions::routes());
    Router::new()
        .nest("/items", items)
        .merge(export::routes())
        .route_layer(axum::middleware::from_fn(system::refuse_system))
}

/// The key a request names an item of `coll` by; refused before it is read when the caller holds no right to the collection.
async fn key_of(s: &AppState, coll: &str, raw: &str, caller: &Caller) -> ApiResult<Key> {
    s.services.items.key(coll, raw, caller).await
}
