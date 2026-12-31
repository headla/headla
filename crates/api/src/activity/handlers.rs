//! `/activity`: the log of changes, sortable and filterable by item.

use super::dto::activity_json;
use crate::http::error::ApiResult;
use crate::http::extract::{Auth, ItemQuery, RawQuery};
use crate::http::reply::Reply;
use crate::http::state::AppState;
use axum::extract::State;
use axum::routing::get;
use axum::Router;
use headla_core::{ActivityQuery, Query};

pub fn routes() -> Router<AppState> {
    Router::new().route("/", get(list))
}

/// `limit`, `page`/`offset` and `sort` from the items query, plus the filters
/// `collection`, `item` (with `collection`: one item's history), `action`,
/// `user`, `from` and `to` (days as `YYYY-MM-DD` in `zone`, UTC by default), and `role` (the changes of one role: the role, its grants and its row policies).
fn activity_query(q: &Query, pairs: &[(String, String)]) -> ApiResult<ActivityQuery> {
    let find = |key: &str| pairs.iter().find(|(k, _)| k == key).map(|(_, v)| v.clone());
    Ok(ActivityQuery {
        limit: q.limit,
        max_limit: q.max_limit,
        offset: q.effective_offset()?,
        sort: q.sort.clone(),
        item: find("collection").zip(find("item")),
        collection: find("collection"),
        action: find("action"),
        user: find("user"),
        from: find("from"),
        to: find("to"),
        zone: find("zone"),
        role: find("role"),
        // Never from the request: the service sets it from what the caller may read.
        role_scope: Default::default(),
    })
}

#[utoipa::path(get, path = "/activity", tag = "activity", params(crate::http::openapi::PageParams, crate::http::openapi::SortParams, super::dto::ActivityQueryParams), security(("bearer" = []), ()),
    responses((status = 200, body = crate::http::openapi::List<headla_wire::activity::Entry>, description = "Changes, newest first unless sorted with `sort`; filter with `collection`, `item`, `action`, `user`, `from`, `to` and `role` (one role, its grants and its row policies). Each entry carries `request_id` and, for items, the changed fields `before` and `after` the caller may read")))]
pub async fn list(
    State(s): State<AppState>,
    Auth(acc): Auth,
    ItemQuery(q): ItemQuery,
    RawQuery(pairs): RawQuery,
) -> ApiResult<Reply> {
    let list = s
        .services
        .activity
        .list(&activity_query(&q, &pairs)?, &acc)
        .await?;
    Ok(Reply::data(activity_json(&list)))
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::http::extract::pairs;

    #[test]
    fn the_query_carries_sort_paging_and_the_item() {
        let p = pairs("limit=10&page=3&sort=-user&collection=articles&item=7");
        let q = Query::parse(&p).unwrap_or_default();
        let a = activity_query(&q, &p).unwrap_or_default();
        assert_eq!((a.limit, a.offset), (10, 20));
        assert_eq!(a.sort, vec!["-user"]);
        assert_eq!(a.item, Some(("articles".to_string(), "7".to_string())));
        let none = activity_query(&Query::default(), &[]).unwrap_or_default();
        assert_eq!(none.item, None, "both collection and item are needed");
        let half = activity_query(&Query::default(), &pairs("item=7")).unwrap_or_default();
        assert_eq!(half.item, None);
        let f = activity_query(
            &Query::default(),
            &pairs("action=update&user=u1&from=2026-11-01&to=2026-11-30&role=editor"),
        )
        .unwrap_or_default();
        assert_eq!(f.role.as_deref(), Some("editor"));
        assert_eq!(f.action.as_deref(), Some("update"));
        assert_eq!(f.user.as_deref(), Some("u1"));
        assert_eq!(
            (f.from.as_deref(), f.to.as_deref()),
            (Some("2026-11-01"), Some("2026-11-30"))
        );
        // Issue #770: a page whose offset does not fit is refused, never wrapped.
        let huge = Query {
            page: Some(usize::MAX),
            limit: 2,
            ..Query::default()
        };
        assert!(activity_query(&huge, &[]).is_err());
    }
}
