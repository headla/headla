//! `/search`: the search of every collection the caller may read at once (issue #29), as the global search of the admin asks it.

use crate::http::error::ApiResult;
use crate::http::extract::{Auth, RawQuery};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use crate::search::dto::{groups_json, SearchAsked};
use axum::extract::State;
use axum::routing::get;
use axum::Router;

pub fn routes() -> Router<AppState> {
    Router::new().route("/", get(everywhere))
}

#[utoipa::path(get, path = "/search", tag = "search", params(crate::search::dto::SearchQueryParams), security(("bearer" = []), ()), responses((status = 200, body = crate::http::openapi::List<headla_wire::search::Group>, description = "The hits of `search` in every collection the caller may read, grouped by collection, at most `limit` of each (5 when left out, 1 to 20), best first; a collection with no hit is left out. The grants, the column grants and the row policies of the caller apply, as in the list of each collection"), (status = 400, description = "A `limit` that is not a whole number from 1 to 20")))]
pub async fn everywhere(
    State(s): State<AppState>,
    Auth(acc): Auth,
    RawQuery(pairs): RawQuery,
) -> ApiResult<Reply> {
    let asked = SearchAsked::read(&pairs)?;
    let locale = s.services.users.search_locale(&acc, asked.locale).await;
    let found = s
        .services
        .search
        .everywhere(&asked.search, locale.as_deref(), asked.per, &acc)
        .await?;
    Ok(Reply::data(groups_json(&found)?))
}
