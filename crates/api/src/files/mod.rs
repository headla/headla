//! The files domain over HTTP (issue #3): `POST /files` (multipart), `GET /files`, `GET|PATCH|DELETE /files/{id}` for the metadata,
//! `/files/{id}/revisions` for its versions, `/files/{id}/draft`, `/publish` and `/schedules` for what waits for it (`items/revisions.rs`),
//! `GET /files/export` for all of them as one file (issue #1436), and `GET /assets/{id}` for the
//! bytes, with resize, crop and fit on request. Who may do what is decided by the grants and row policies of the
//! collection `files`, as for any collection.

pub mod answers;
pub mod export;
mod form;
pub mod handlers;
mod range;
pub mod revisions;
mod send;

pub use send::Unhurried;

use crate::http::state::AppState;
use axum::extract::DefaultBodyLimit;
use axum::middleware::map_request;
use axum::routing::{get, post};
use axum::Router;
use std::convert::Infallible;

/// `/files` and `/assets`.
pub fn routes() -> Router<AppState> {
    // The upload route reads its own limit (the one of the project, which the handler checks as the bytes come in), so the general
    // limit of the API, made for JSON, does not apply to it.
    let upload = post(handlers::upload)
        .layer::<_, Infallible>(map_request(form::watch))
        .layer(DefaultBodyLimit::disable())
        .get(handlers::list);
    Router::new()
        .route("/files", upload)
        .route(
            "/files/{id}",
            get(handlers::read)
                .patch(handlers::update)
                .delete(handlers::delete),
        )
        .route("/assets/{id}", get(handlers::asset))
        .merge(export::routes())
        .merge(revisions::routes())
        .merge(crate::items::revisions::waiting("/files/{id}"))
}
