//! A list read by cursor (issue #525, `after=`): the rows after the cursor in the order of the list, found by
//! [`crate::query::keyset`] instead of an `OFFSET`, and the cursor of the page after them when this one is full.

use super::read::read_one;
use super::{fetch_kept, ItemRows, Reader};
use crate::query::{apply_order_in, keyset};
use headla_core::*;
use sea_query::{Condition, SelectStatement};
use serde_json::Value;
use sqlx::PgConnection;

/// The SELECT of one part of the page: the list's condition and the part's, in the order of the list, at most `limit` rows.
fn part(
    r: &Reader<'_>,
    c: &Collection,
    q: &Query,
    cond: Condition,
    limit: u64,
) -> ApiResult<SelectStatement> {
    let coll = c.collection.as_str();
    let mut sel = ItemRows::of(r.snap, coll).matching(cond);
    apply_order_in(&mut sel, c, "t0", &q.sort, Some(r.snap))?;
    sel.limit(limit);
    Ok(sel)
}

/// The place in the list `cursor` names; None for the start. A cursor that names its row by the key alone (sort values too long
/// for a cursor, issue #1010) is the place that row has now, read as the caller. A row that is gone, or that the caller may not
/// read, is refused with one message for both.
async fn place(
    conn: &mut PgConnection,
    r: &Reader<'_>,
    c: &Collection,
    (sort, cursor): (&[String], &Cursor),
) -> ApiResult<Option<Vec<Value>>> {
    let id = match cursor {
        Cursor::Start => return Ok(None),
        Cursor::From(values) => return Ok(Some(values.clone())),
        Cursor::Row(id) => *id,
    };
    let coll = c.collection.as_str();
    let row = match id.is_of(c.id_spec().key_kind()) {
        true => read_one(conn, &ItemRows::of(r.snap, coll), id).await?,
        false => None,
    };
    let row = row.ok_or_else(|| {
        ApiError::invalid_query(
            "\"after\": the item this page starts after is no longer there; begin again with \"start\".",
        )
    })?;
    keyset::place_of(c, sort, &row).map(Some)
}

/// The rows of the page after `cursor` among those `cond` finds, and the cursor of the next page (None when this one is not
/// full: there is no next page). A `limit` of -1 reads every row after the cursor, or is refused when an answer cannot hold them.
pub(super) async fn read_after(
    conn: &mut PgConnection,
    r: &Reader<'_>,
    c: &Collection,
    q: &Query,
    (cond, cursor): (Condition, &Cursor),
) -> ApiResult<(Vec<Item>, Option<Cursor>)> {
    let from = place(conn, r, c, (&q.sort, cursor)).await?;
    let plan = keyset::after(c, "t0", &q.sort, from.as_deref())?;
    let limit = q.max_limit.rows(q.limit);
    let main = part(r, c, q, cond.clone().add(plan.main), limit)?;
    let mut rows = Kept::new(Keep::answer(c, q));
    fetch_kept(conn, main, &mut rows).await?;
    let left = limit.saturating_sub(rows.count() as u64);
    if let (Some(tail), true) = (plan.tail, left != 0) {
        fetch_kept(conn, part(r, c, q, cond.add(tail), left)?, &mut rows).await?;
    }
    let rows = q.max_limit.whole(q.limit, rows.into_rows())?;
    let full = rows.len() as u64 == limit;
    let next = match rows.last() {
        Some(last) if full => Some(Cursor::From(keyset::place_of(c, &q.sort, last)?)),
        _ => None,
    };
    Ok((rows, next))
}
