//! Every API route, merged from the routes of the domains, and the answers for a path or method that does not
//! exist.

use crate::http::error::{ApiError, ApiResult};
use crate::http::extract::{Auth, ItemQuery};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use crate::{
    access, activity, auth, automations, files, items, jobs, model, search, settings, system, users,
};
use axum::http::{Method, Uri};
use axum::Router;
use headla_core::items::told;
use headla_core::ApiError as CoreError;

/// Every API route.
pub fn routes() -> Router<AppState> {
    Router::new()
        .merge(system::routes())
        .merge(auth::routes())
        .merge(items::routes())
        .merge(files::routes())
        .merge(jobs::routes())
        .merge(search::routes())
        .merge(automations::routes())
        .merge(model::routes())
        .merge(users::routes())
        .merge(access::routes())
        .merge(activity::routes())
        .merge(settings::routes())
}

/// A path that exists, used with a method it does not have: 405 with the problem document. The
/// router adds the `Allow` header that lists the methods it does have (RFC 9110, section 15.5.6;
/// OWASP REST Security Cheat Sheet, "Restrict HTTP methods").
pub async fn method_not_allowed(method: Method, uri: Uri) -> ApiResult<Reply> {
    Err(ApiError(CoreError::MethodNotAllowed(format!(
        "The method {} is not allowed for {}.",
        told(method.as_str()),
        told(uri.path())
    ))))
}

/// An unknown route: the caller and query are still checked first, as
/// for every route that needs an identity.
pub async fn not_found(_auth: Auth, _query: ItemQuery, uri: Uri) -> ApiResult<Reply> {
    Err(ApiError(CoreError::RouteNotFound(format!(
        "Route {} doesn't exist.",
        told(uri.path())
    ))))
}
