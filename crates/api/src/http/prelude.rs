//! What every handler module names (issue #531): the result, the caller and body extractors, the reply, the shared state,
//! the path and state extractors of axum, the headers, the status codes and the router. A handler module starts with
//! `use crate::http::prelude::*;` and imports the rest it needs by name.

pub use crate::http::error::ApiResult;
pub use crate::http::extract::{Auth, JsonBody};
pub use crate::http::reply::Reply;
pub use crate::http::state::AppState;
pub use axum::extract::{Path, State};
pub use axum::http::{HeaderMap, StatusCode};
pub use axum::Router;
