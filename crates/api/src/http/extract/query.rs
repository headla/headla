//! Query-string extractors: the raw pairs, and the parsed items query.

use crate::http::error::ApiError;
use crate::http::extract::caller::known_caller;
use crate::http::state::AppState;
use axum::extract::FromRequestParts;
use axum::http::request::Parts;
use headla_core::Query;
use utoipa::openapi::path::{Parameter, ParameterIn};
use utoipa::IntoParams;

/// Decoded query-string pairs, in order (`filter[a][_eq]=x` keeps its brackets).
#[derive(Debug)]
pub struct RawQuery(pub Vec<(String, String)>);

pub fn pairs(qs: &str) -> Vec<(String, String)> {
    form_urlencoded::parse(qs.as_bytes())
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect()
}

impl<S: Send + Sync> FromRequestParts<S> for RawQuery {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, _: &S) -> Result<Self, Self::Rejection> {
        Ok(RawQuery(pairs(parts.uri.query().unwrap_or(""))))
    }
}

/// `fields`, `filter`, `search`, `locale`, `sort`, `limit`, `offset`, `page`, `count`, `aggregate`;
/// bad values are a 400 INVALID_QUERY_PARAMETER. A search without `locale` carries the language the signed-in person chose (issue #292),
/// here once for every route that reads this query; the language is looked up only then.
#[derive(Debug)]
pub struct ItemQuery(pub Query);

impl FromRequestParts<AppState> for ItemQuery {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let pairs = pairs(parts.uri.query().unwrap_or(""));
        let q = Query::parse_within(&pairs, state.edge.max_limit).map_err(ApiError)?;
        Ok(ItemQuery(read_as_caller(q, parts, state).await))
    }
}

/// `q` with the language the signed-in person chose, for a search without `locale` (issue #292).
async fn read_as_caller(mut q: Query, parts: &mut Parts, state: &AppState) -> Query {
    if q.search.is_some() && q.locale.is_none() {
        if let Some(caller) = known_caller(parts, state).await {
            q.locale = state.services.users.search_locale(&caller, None).await;
        }
    }
    q
}

/// The parameters an export (issue #525) leaves alone: it reads every item in batches of its own, so no page and no count.
const NOT_EXPORTED: [&str; 5] = ["limit", "offset", "page", "after", "count"];

/// The items query of an export (`GET /export/{collection}`, issue #525): what [`ItemQuery`] reads, with the same language for a
/// search, so the export finds the rows of the list the caller sees; `limit`, `offset`, `page`, `after` and `count` are not read.
#[derive(Debug)]
pub struct ExportQuery(pub Query);

impl FromRequestParts<AppState> for ExportQuery {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let read: Vec<_> = pairs(parts.uri.query().unwrap_or(""))
            .into_iter()
            .filter(|(k, _)| !NOT_EXPORTED.contains(&k.as_str()))
            .collect();
        let q = Query::parse_within(&read, state.edge.max_limit).map_err(ApiError)?;
        Ok(ExportQuery(read_as_caller(q, parts, state).await))
    }
}

/// The parameters of [`ItemQuery`] as the OpenAPI document describes them, once for every route that reads them
/// (`params(ItemQueryParams)`). Only a description: [`Query::parse`] reads the query string.
#[derive(Debug, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ItemQueryParams {
    /// The fields to answer with, at most 200, separated by commas; `*` for all, `author.name` for a field of a related entry. The lists of
    /// linked entries hold together at most as many as `limit` may be, at every level, and an entry counts each time it is shown; more is a
    /// 400. So is an answer with more than ten times that number of entries in all, those that a field shows alone included,
    /// and one whose own entries, or whose entries shown in others, take more than 64 MB. The answer of a write that would hold more has
    /// only the ids.
    pub fields: Option<String>,
    /// A filter as a JSON object (`{"status": {"_eq": "published"}}`); `filter[status][_eq]=published` is the same. It holds at most 200
    /// conditions, those of all its groups together.
    pub filter: Option<String>,
    /// Words to search for in the text fields, at most 100.
    pub search: Option<String>,
    /// The locale of the person who searches (`en-US`, `de`): a day with the year last in `search` (`11/29/2026`) is read in the order it writes
    /// days in. When left out, the language the signed-in person chose; with neither, only the days that cannot be mixed up are read.
    pub locale: Option<String>,
    /// The fields to sort by, at most 20, separated by commas; a leading `-` sorts newest or largest first.
    pub sort: Option<String>,
    /// How many entries to answer with (100 when left out), at most 10,000 (the server can set another number); -1 for as many as an
    /// answer holds. A larger number, or -1 when there are more, is a 400: read them page by page with `after` (`page` where a list has
    /// no `after`) or with the export.
    #[param(minimum = -1)]
    pub limit: Option<i64>,
    /// How many entries to skip.
    #[param(minimum = 0)]
    pub offset: Option<u64>,
    /// The page of `limit` entries to answer with; pages count from 1; 0 is read as 1.
    #[param(minimum = 0)]
    pub page: Option<u64>,
    /// The counts to add: `all`, `matching`, `estimate` (about as many as `matching`, from the statistics) or `*` for the two
    /// exact ones, separated by commas.
    pub count: Option<String>,
    /// Aggregates as a JSON object (`{"sum": ["views"], "count": "*"}`), at most 20 figures.
    pub aggregate: Option<String>,
}

/// The cursor of a list of items (issue #525), beside [`ItemQueryParams`] on `GET /items/{collection}`.
#[derive(Debug, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct CursorParams {
    /// Pages by cursor: `start` for the first page, then the `next` of the answer before. As fast deep into a large list as on its
    /// first page; not with `page`, `offset` or `aggregate`, and only with a sort by the collection's own fields.
    pub after: Option<String>,
}

/// The parameters of an export (`GET /export/{collection}`, issue #525): what to export and in which order, as a list reads them.
#[derive(Debug, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ExportQueryParams {
    /// The format of the file: `csv` (when left out).
    pub format: Option<String>,
    /// The fields to export, at most 200, separated by commas; `*` for all, `author.name` for a field of a related entry. A field the caller
    /// may not read is left out. An export has no largest number of entries; one entry that alone shows more than ten times as many linked
    /// entries as `limit` of a list may be, or more than 64 MB of them, is a 400, or breaks the download off when it is not among the first.
    pub fields: Option<String>,
    /// A filter as a JSON object (`{"status": {"_eq": "published"}}`); `filter[status][_eq]=published` is the same. It holds at most 200
    /// conditions, those of all its groups together.
    pub filter: Option<String>,
    /// Words to search for in the text fields, at most 100.
    pub search: Option<String>,
    /// The locale of the person who searches (`en-US`, `de`), as a list reads it; when left out, the language the signed-in person chose.
    pub locale: Option<String>,
    /// The fields to sort by (the collection's own), at most 20, separated by commas; a leading `-` sorts newest or largest first.
    pub sort: Option<String>,
}

/// The parameter of [`ItemQuery`] that a route reads when it lists without filters (`GET /users`): `sort`.
#[derive(Debug, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct SortParams {
    /// The fields to sort by, at most 20, separated by commas; a leading `-` sorts newest or largest first.
    pub sort: Option<String>,
}

/// The paging parameters of [`ItemQuery`], for a route that pages a list it does not filter, search or count
/// (`GET /jobs`, `GET /activity`, `GET /users`, `GET /roles`, the versions of an item). Each route says its default `limit` in its
/// own description. They are taken from [`ItemQueryParams`], so the two never describe one parameter in two ways (issue #1242).
#[derive(Debug)]
pub struct PageParams;

impl IntoParams for PageParams {
    fn into_params(place: impl Fn() -> Option<ParameterIn>) -> Vec<Parameter> {
        let mut all = ItemQueryParams::into_params(place);
        all.retain(|p| ["limit", "offset", "page"].contains(&p.name.as_str()));
        for page in all.iter_mut().filter(|p| p.name == "page") {
            page.description = Some("The page of `limit` entries to answer with; pages count from 1; 0 is read as 1. `GET /users` and `GET /roles` have no default `limit`: there a `page` without a `limit` is a 400, and so is one with a `limit` of -1.".into());
        }
        for limit in all.iter_mut().filter(|p| p.name == "limit") {
            limit.description = Some("How many entries to answer with, at most 10,000 (the server can set another number); a larger number is a 400. `GET /jobs` and the versions of an item or a file answer 200 at most, whatever larger number is asked for. -1 and 0 are read by each route in its own way: `GET /activity`, `GET /users` and `GET /roles` answer every entry for -1 (a 400 when there are more than an answer holds) and none for 0, `GET /jobs` answers 25 (its default) for both, and the versions of an item answer 1 entry for both. Left out, `GET /users` and `GET /roles` answer every entry as for -1, the others a page.".into());
        }
        all
    }
}

#[cfg(test)]
mod tests {
    use super::pairs;

    #[test]
    fn query_strings_are_decoded_in_order() {
        assert_eq!(
            pairs("filter%5Bslug%5D%5B_eq%5D=a+b&sort=-views&sort=title&empty="),
            vec![
                ("filter[slug][_eq]".to_string(), "a b".to_string()),
                ("sort".to_string(), "-views".to_string()),
                ("sort".to_string(), "title".to_string()),
                ("empty".to_string(), String::new()),
            ]
        );
        assert!(pairs("").is_empty());
    }
}
