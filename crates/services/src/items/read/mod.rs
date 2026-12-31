//! Reading items: `list` and `get`, with the cache per caller, the permission and column checks, and the shaping of the rows
//! the repository found (`expand`: the fields asked for, and relations expanded through the ordinary read).

mod expand;
mod related;
mod search;

pub(crate) use search::display_of;

#[cfg(test)]
#[path = "relation_fields_tests.rs"]
mod relation_fields_tests;

#[cfg(test)]
#[path = "written_tests.rs"]
mod written_tests;

#[cfg(test)]
#[path = "related_columns_tests.rs"]
mod related_columns_tests;

#[cfg(test)]
#[path = "cached_list_tests.rs"]
mod cached_list_tests;

#[cfg(test)]
mod fixture_tests;

use super::ItemService;
use crate::shared::crud::CrudService;
use expand::Reading;
use headla_access::{check_read_columns, visible, Access};
use headla_core::*;
use headla_db::{Found, Reader};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::iter::successors;

/// A list read: the items, the counts asked for, and the cursor of the next page of a list read with `after` (issue #525).
#[derive(Debug, Clone, PartialEq)]
pub struct Listed {
    pub data: Value,
    pub count: Value,
    pub next: Option<Cursor>,
}

impl Listed {
    /// The form a list is kept in the cache in.
    fn to_cached(&self) -> Value {
        json!([self.data, self.count, self.next])
    }

    /// The list a cache entry holds. None when this version cannot read the entry (one written before an upgrade, issue #1088): that
    /// is a miss, never a fault of the request.
    fn from_cached(entry: Value) -> Option<Listed> {
        let Value::Array(parts) = entry else {
            return None;
        };
        let [data, count, next] = <[Value; 3]>::try_from(parts).ok()?;
        let next = match next {
            Value::Null => None,
            next => Some(Cursor::parse(next.as_str()?).ok()?),
        };
        Some(Listed { data, count, next })
    }
}

impl ItemService {
    /// `GET /items/:collection`: (data, counts).
    pub async fn list(&self, coll: &str, q: &Query, caller: &Caller) -> ApiResult<(Value, Value)> {
        let listed = self.list_page(coll, q, caller).await?;
        Ok((listed.data, listed.count))
    }

    /// [`ItemService::list`] for a reader that takes the first items alone when all of them are more than an answer holds (issue #1731): the
    /// list is read again with half of the `limit`, down to one item. The counts are those of the whole list.
    pub(crate) async fn list_that_fits(
        &self,
        coll: &str,
        q: &Query,
        caller: &Caller,
    ) -> ApiResult<(Value, Value)> {
        let mut read = self.list(coll, q, caller).await;
        let halves = successors(Some(q.limit), |n| (*n > 1).then_some(n / 2));
        for limit in halves.skip(1) {
            if !matches!(read, Err(ApiError::TooManyItems(_))) {
                break;
            }
            let fewer = Query { limit, ..q.clone() };
            read = self.list(coll, &fewer, caller).await;
        }
        read
    }

    /// `GET /items/:collection` with everything the answer carries: the items, the counts and the cursor of the next page.
    pub async fn list_page(&self, coll: &str, q: &Query, caller: &Caller) -> ApiResult<Listed> {
        self.read_list(coll, q, caller, true).await
    }

    /// A list read after every check of [`ItemService::list`], through the cache when `cached` (an export reads its pages
    /// past it, so a large export does not fill it). A list that changes with the time alone is never kept there (issue #1166).
    pub(crate) async fn read_list(
        &self,
        coll: &str,
        q: &Query,
        caller: &Caller,
        cached: bool,
    ) -> ApiResult<Listed> {
        let a = self.access().await?;
        let (c, seen) = readable(&a, coll, q, caller)?;
        let key = match cached && !a.moves_with_time(caller, coll, q) {
            true => self.cache_key("items", coll, "", q, caller).await,
            false => None,
        };
        if let Some(hit) = self.cached(&key).await.and_then(Listed::from_cached) {
            return Ok(hit);
        }
        let listed = self.found(&a, (&c, &seen), q, caller).await?;
        self.remember(key, &listed.to_cached()).await;
        Ok(listed)
    }

    /// The rows the repository finds for `q`, shaped into the answer (the fields asked for, relations expanded).
    async fn found(
        &self,
        a: &Access,
        (c, seen): (&Collection, &Collection),
        q: &Query,
        caller: &Caller,
    ) -> ApiResult<Listed> {
        // A search goes through the links the caller may read the titles of (looked up only when there is something to search for).
        let searching = Query {
            search_through: match q.search.as_deref().map(str::trim) {
                Some(s) if !s.is_empty() => search::through(a, seen, caller),
                _ => Vec::new(),
            },
            ..q.clone()
        };
        let q = &searching;
        let reader = Reader {
            snap: &a.snap,
            caller,
        };
        let page = self.items.list(&reader, seen, q).await?;
        let shown = |rows| self.shown((a, &reader), (&c.collection, rows), q);
        let data = match page.found {
            Found::Aggregate(v) => v,
            Found::Rows(rows) if c.is_single => match rows.into_iter().next() {
                Some(row) => shown(vec![row]).await?.pop().unwrap_or(Value::Null),
                None => defaults(seen),
            },
            Found::Rows(rows) => Value::Array(shown(rows).await?),
        };
        let (count, next) = (page.count, page.next);
        Ok(Listed { data, count, next })
    }

    /// `GET /items/:collection/:id`.
    pub async fn get(&self, coll: &str, id: Key, q: &Query, caller: &Caller) -> ApiResult<Value> {
        let a = self.access().await?;
        a.collection(coll).ok_or_else(ApiError::forbidden)?;
        a.require(caller, coll, "select")?;
        let key = match a.moves_with_time(caller, coll, q) {
            true => None,
            false => {
                let id = id.to_string();
                self.cache_key("item", coll, &id, q, caller).await
            }
        };
        if let Some(v) = self.cached(&key).await {
            return Ok(v);
        }
        let reader = Reader {
            snap: &a.snap,
            caller,
        };
        let row = self
            .items
            .get(&reader, coll, id)
            .await?
            .ok_or_else(super::item_not_found)?;
        let shown = self.shown((&a, &reader), (coll, vec![row]), q).await?;
        let v = shown.into_iter().next().ok_or_else(super::item_not_found)?;
        self.remember(key, &v).await;
        Ok(v)
    }

    /// The items `ids` of `coll` in this order, one for each, for the answer of a write; one that is not read (the caller may not, or it
    /// is gone) holds its key alone, so the answer names every item written (issue #1648). The lists of linked items count together, as
    /// in a list (issue #1490), and so does the memory of the items (issue #1687).
    pub async fn read_back(
        &self,
        coll: &str,
        ids: &[Key],
        q: &Query,
        caller: &Caller,
    ) -> ApiResult<Vec<Value>> {
        let a = self.access().await?;
        let c = a.collection(coll).ok_or_else(ApiError::forbidden)?;
        a.require(caller, coll, "select")?;
        let reader = Reader {
            snap: &a.snap,
            caller,
        };
        let keep = Keep::answer(&visible(&a, c, caller, "select"), q);
        let found = self.items.by_ids(&reader, coll, (ids, &keep)).await?;
        let by_id: HashMap<Key, Item> = found
            .into_iter()
            .filter_map(|row| Some((pk(&row)?, row)))
            .collect();
        // An item that is named twice is there twice, and counts so.
        let mut rows = Kept::new(keep);
        for row in ids.iter().filter_map(|id| by_id.get(id)) {
            rows.add(row.clone())?;
        }
        let shown = self
            .shown((&a, &reader), (coll, rows.into_rows()), q)
            .await?;
        let mut shown = shown.into_iter();
        let mut named = |id: &Key| {
            let read = by_id.contains_key(id).then(|| shown.next()).flatten();
            read.unwrap_or_else(|| json!({"id": id.to_value()}))
        };
        Ok(ids.iter().map(&mut named).collect())
    }

    /// The rows of one answer as the caller sees them.
    async fn shown(
        &self,
        (access, reader): (&Access, &Reader<'_>),
        (coll, rows): (&str, Vec<Item>),
        q: &Query,
    ) -> ApiResult<Vec<Value>> {
        let reading = Reading {
            access,
            caller: reader.caller,
            reader,
            items: self.items.as_ref(),
            max_limit: q.max_limit,
            shown_so_far: ShownSoFar::default(),
        };
        reading.project(coll, rows, &q.fields).await
    }
}

/// The collection `coll` and what `caller` sees of it, when they may read it and every column `q` filters and sorts by.
pub(super) fn readable(
    a: &Access,
    coll: &str,
    q: &Query,
    caller: &Caller,
) -> ApiResult<(Collection, Collection)> {
    let c = a
        .collection(coll)
        .cloned()
        .ok_or_else(ApiError::forbidden)?;
    a.require(caller, coll, "select")?;
    let seen = visible(a, &c, caller, "select");
    check_read_columns(a, caller, &c, q)?;
    Ok((c, seen))
}

/// The item of a single-item collection that does not exist yet: the default of every field.
fn defaults(c: &Collection) -> Value {
    Value::Object(
        c.fields
            .iter()
            .map(|f| (f.field.clone(), f.default_value.clone()))
            .collect(),
    )
}
