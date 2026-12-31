//! `GET /items/:collection` and `GET /items/:collection/:id` as SQL: the rows, and nothing done to them.

use super::aggregate::aggregate;
use super::linked_terms::links_of_terms;
use super::{fetch_kept, fetch_on, Found, ItemRows, Page, Reader};
use crate::query::{apply_order_in, filter_cond, rank_expr, search_cond};
use headla_core::*;
use sea_query::{Condition, Order};
use serde_json::{json, Map, Value};
use sqlx::PgConnection;

/// `filter` and `search` as one condition over alias `t0`.
async fn conditions(
    conn: &mut PgConnection,
    r: &Reader<'_>,
    c: &Collection,
    q: &Query,
) -> ApiResult<Condition> {
    let mut cond = Condition::all();
    if let Some(f) = &q.filter {
        cond = cond.add(filter_cond(r.snap, &c.collection, "t0", f, 0)?);
    }
    if let Some(s) = &q.search {
        let links = links_of_terms(conn, c, (s, &q.search_through), &cond).await?;
        cond = cond.add(search_cond(c, "t0", s, &links, q.date_order()));
    }
    Ok(cond)
}

/// The counts asked for with `count=` (the registry [`super::counts`]), each as the caller.
async fn counts(
    conn: &mut PgConnection,
    coll: &str,
    cond: &Condition,
    q: &Query,
) -> ApiResult<Map<String, Value>> {
    let mut counts = Map::new();
    for kind in super::counts::shared().all() {
        if q.wants_count(kind.id()) {
            let n = kind.count(conn, coll, cond).await?;
            counts.insert(kind.id().into(), json!(n));
        }
    }
    Ok(counts)
}

/// Items of collection `c` (as the caller sees it): the data and the counts asked for.
pub async fn read_items(
    conn: &mut PgConnection,
    r: &Reader<'_>,
    c: &Collection,
    q: &Query,
) -> ApiResult<Page> {
    let coll = c.collection.as_str();
    let cond = conditions(conn, r, c, q).await?;
    let count = Value::Object(counts(conn, coll, &cond, q).await?);
    if !q.aggregate.is_empty() {
        let found = Found::Aggregate(aggregate(conn, c, cond, &q.aggregate).await?);
        return Ok(Page {
            found,
            count,
            next: None,
        });
    }
    if let (Some(cursor), false) = (&q.after, c.is_single) {
        let (rows, next) = super::after::read_after(conn, r, c, q, (cond, cursor)).await?;
        return Ok(Page {
            found: Found::Rows(rows),
            count,
            next,
        });
    }
    let mut sel = ItemRows::of(r.snap, coll).matching(cond);
    // A search without a sort is ranked: the rows whose text holds the words most come first (issue #29); the key breaks a tie.
    let rank = q.search.as_deref().filter(|_| q.sort.is_empty());
    if let Some(rank) = rank.and_then(|s| rank_expr(c, "t0", s)) {
        sel.order_by_expr(rank, Order::Desc);
    }
    apply_order_in(&mut sel, c, "t0", &q.sort, Some(r.snap))?;
    if c.is_single {
        sel.limit(1);
    } else {
        sel.limit(q.max_limit.rows(q.limit));
        sel.offset(q.effective_offset()?.unsigned_abs());
    }
    let mut rows = Kept::new(Keep::answer(c, q));
    fetch_kept(conn, sel, &mut rows).await?;
    let rows = q.max_limit.whole(q.limit, rows.into_rows())?;
    Ok(Page {
        found: Found::Rows(rows),
        count,
        next: None,
    })
}

/// One row: None when it is missing or hidden by RLS.
pub async fn read_one(
    conn: &mut PgConnection,
    rows: &ItemRows,
    id: Key,
) -> ApiResult<Option<Item>> {
    let found = fetch_on(conn, rows.by_id(id)?).await?;
    Ok(found.into_iter().next())
}
