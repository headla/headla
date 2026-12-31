//! The model domain over HTTP: collections, fields, relations, and the export and import of the model.

mod body_aliases;
pub mod dto;
pub mod handlers;
pub mod import_dto;
mod index_dto;
mod layout_dto;
pub mod listed_words;
mod order_dto;
mod relation_dto;
mod rename_dto;
mod rules_dto;

#[cfg(test)]
mod body_change_tests;
#[cfg(test)]
mod body_schema_tests;

use crate::http::state::AppState;
use axum::Router;

/// `/collections`, `/fields`, `/indexes`, `/relations` and `/model`.
pub fn routes() -> Router<AppState> {
    Router::new()
        .nest("/collections", handlers::collections::routes())
        .nest("/fields", handlers::fields::routes())
        .nest("/indexes", handlers::indexes::routes())
        .nest("/relations", handlers::relations())
        .nest("/model", handlers::export())
}
