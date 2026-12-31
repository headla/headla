//! The item repository: reads and writes in the caller's request transaction, so PostgreSQL row-level security decides
//! which rows are seen or changed. A read gives rows and nothing else: which fields are shown, and the expansion of
//! relations (`author.name`), are the item service's (`headla-services` `items/read`), which reads each target
//! collection through `by_ids` like any other read.

mod after;
mod aggregate;
mod batch;
mod count;
pub mod counts;
mod deletable;
mod fetch;
mod history;
pub mod linked_terms;
mod read;
pub(crate) mod revision_write;
pub mod revisions;
mod select;
mod write;

pub use count::{count_on, select_count};
use fetch::fetch_kept;
pub use fetch::fetch_on;
use history::Logged;
pub use select::ItemRows;

use crate::tx::{begin_as, end_read, Ended};
use crate::{commit, Db};
use async_trait::async_trait;
use headla_core::*;
use sea_query::{Alias, SelectStatement};
use serde_json::Value;

/// Who is reading: the data model the filters are read against, and the caller whose database role the read runs as.
pub struct Reader<'a> {
    pub snap: &'a Snapshot,
    pub caller: &'a Caller,
}

/// What a list read found.
#[derive(Debug, Clone, PartialEq)]
pub enum Found {
    /// The rows (all their columns; the service picks the fields the caller may see and asked for).
    Rows(Vec<Item>),
    /// The answer of an aggregate query (`aggregate[count]=*`).
    Aggregate(Value),
}

/// A list read: what was found, the counts asked for with `count`, and the cursor of the next page of a list read with
/// `after` (None when this page was the last, or the list is not read by cursor).
#[derive(Debug, Clone, PartialEq)]
pub struct Page {
    pub found: Found,
    pub count: Value,
    pub next: Option<Cursor>,
}

impl std::fmt::Debug for Reader<'_> {
    /// Names the type only: it holds a connection and filters.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Reader").finish_non_exhaustive()
    }
}

/// The most keys one statement reads: PostgreSQL binds no more than 65,535 values in one.
const KEYS_A_READ: usize = 10_000;

#[async_trait]
pub trait ItemRepository: Send + Sync {
    /// The rows of `c` (as the caller may see it) that `q` asks for.
    async fn list(&self, r: &Reader<'_>, c: &Collection, q: &Query) -> ApiResult<Page>;
    /// One row; None when missing or hidden by RLS.
    async fn get(&self, r: &Reader<'_>, coll: &str, id: Key) -> ApiResult<Option<Item>>;
    /// The rows of `coll` with these ids, each once, in one read for up to 10,000 of them (those RLS hides are not there). No ids, no read.
    /// `keep` says what is kept of each row, and how much memory they may take together.
    async fn by_ids(
        &self,
        r: &Reader<'_>,
        coll: &str,
        ids: (&[Key], &Keep),
    ) -> ApiResult<Vec<Item>>;
    /// The rows of `coll` whose column holds one of these keys, in key order, in one read for up to 10,000 keys (those RLS hides are
    /// not there): the link rows of a field with no column. `link` names the column and the most rows read for all the keys together
    /// (None: all). No keys, no read. `keys` come with what is kept of each row.
    async fn linked(
        &self,
        r: &Reader<'_>,
        coll: &str,
        link: (&str, Option<u64>),
        keys: (&[Key], &Keep),
    ) -> ApiResult<Vec<Item>>;
    /// Run the writes in order in one transaction as the caller; returns the key each made or changed. One of them
    /// failing undoes all of them, and the failure names that write.
    async fn apply(&self, caller: &Caller, writes: &[Write]) -> Result<Vec<Key>, Failed>;
    /// Insert as the caller; returns the new id.
    async fn insert(
        &self,
        caller: &Caller,
        coll: &str,
        row: &Row,
        id: Option<Key>,
        audit: Audit,
    ) -> ApiResult<Key>;
    /// Update as the caller; false when no row was changed (nothing is written).
    async fn update(
        &self,
        caller: &Caller,
        coll: &str,
        id: Key,
        row: &Row,
        audit: Audit,
    ) -> ApiResult<bool>;
    /// Delete as the caller; false when no row was removed (nothing is written).
    async fn delete(&self, caller: &Caller, coll: &str, id: Key, audit: Audit) -> ApiResult<bool>;
    /// Does the collection hold an item (system view, no RLS)?
    async fn has_items(&self, coll: &str) -> ApiResult<bool>;
    /// Id of the item of a single-item collection.
    async fn single_item_id(&self, coll: &str) -> ApiResult<Option<Key>>;
    /// May the caller change this item? PostgreSQL decides with the row policies for UPDATE, by taking a lock on the row in a transaction
    /// that is rolled back, so nothing is written.
    async fn can_update(&self, caller: &Caller, coll: &str, id: Key) -> ApiResult<bool>;
    /// May the caller delete this item? The row policies for DELETE decide, read from the catalog and checked by a plain read of the
    /// row, so nothing is removed, no delete action runs and no row is locked (issue #555).
    async fn can_delete(&self, caller: &Caller, coll: &str, id: Key) -> ApiResult<bool>;
}

#[derive(Debug)]
pub struct PgItemRepository {
    pub db: Db,
}

#[async_trait]
impl ItemRepository for PgItemRepository {
    async fn list(&self, r: &Reader<'_>, c: &Collection, q: &Query) -> ApiResult<Page> {
        let mut conn = self.db.connection().await?;
        let mut tx = begin_as(&mut conn, r.caller).await?;
        let out = read::read_items(&mut tx, r, c, q).await;
        if end_read(tx, &out).await == Ended::HalfWay {
            drop(conn.detach());
        }
        out
    }

    async fn get(&self, r: &Reader<'_>, coll: &str, id: Key) -> ApiResult<Option<Item>> {
        let mut tx = self.db.request_tx(r.caller).await?;
        let out = read::read_one(&mut tx, &ItemRows::of(r.snap, coll), id).await;
        let _ = tx.rollback().await;
        out
    }

    async fn by_ids(
        &self,
        r: &Reader<'_>,
        coll: &str,
        (ids, keep): (&[Key], &Keep),
    ) -> ApiResult<Vec<Item>> {
        let mut found = Kept::new(keep.clone());
        for part in each_once(ids).chunks(KEYS_A_READ) {
            let select = |rows: ItemRows, keys| rows.by_ids(keys);
            self.by_keys(r, coll, (part, &mut found), select).await?;
        }
        Ok(found.into_rows())
    }

    async fn linked(
        &self,
        r: &Reader<'_>,
        coll: &str,
        (column, most): (&str, Option<u64>),
        (keys, keep): (&[Key], &Keep),
    ) -> ApiResult<Vec<Item>> {
        let mut found = Kept::new(keep.clone());
        for part in each_once(keys).chunks(KEYS_A_READ) {
            let left = most.map(|most| most.saturating_sub(found.count() as u64));
            if left == Some(0) {
                break;
            }
            let select = |rows: ItemRows, keys| {
                let mut sel = rows.linked(column, keys)?;
                if let Some(left) = left {
                    sel.limit(left);
                }
                Ok(sel)
            };
            self.by_keys(r, coll, (part, &mut found), select).await?;
        }
        let mut found = found.into_rows();
        // Each statement answers in key order, and the rows of one key may come before those of another part.
        found.sort_by_cached_key(pk);
        Ok(found)
    }

    async fn apply(&self, caller: &Caller, writes: &[Write]) -> Result<Vec<Key>, Failed> {
        batch::run(&self.db, caller, writes).await
    }

    async fn insert(
        &self,
        caller: &Caller,
        coll: &str,
        row: &Row,
        id: Option<Key>,
        mut audit: Audit,
    ) -> ApiResult<Key> {
        let mut tx = self.db.request_tx(caller).await?;
        let new_id = Logged::by(caller)
            .insert(&mut tx, (coll, row), id, &mut audit)
            .await?;
        commit(tx, &audit).await?;
        Ok(new_id)
    }

    async fn update(
        &self,
        caller: &Caller,
        coll: &str,
        id: Key,
        row: &Row,
        mut audit: Audit,
    ) -> ApiResult<bool> {
        let mut tx = self.db.request_tx(caller).await?;
        let mut logged = Logged::by(caller);
        if !logged.update(&mut tx, (coll, row), id, &mut audit).await? {
            return Ok(false);
        }
        commit(tx, &audit).await.map(|_| true)
    }

    async fn delete(
        &self,
        caller: &Caller,
        coll: &str,
        id: Key,
        mut audit: Audit,
    ) -> ApiResult<bool> {
        let mut tx = self.db.request_tx(caller).await?;
        let mut logged = Logged::by(caller);
        if !logged.delete(&mut tx, coll, id, &mut audit).await? {
            return Ok(false);
        }
        commit(tx, &audit).await.map(|_| true)
    }

    async fn has_items(&self, coll: &str) -> ApiResult<bool> {
        self.db.has_items(coll).await
    }

    async fn single_item_id(&self, coll: &str) -> ApiResult<Option<Key>> {
        count::single_item_id(&self.db, coll).await
    }

    async fn can_update(&self, caller: &Caller, coll: &str, id: Key) -> ApiResult<bool> {
        let mut tx = self.db.request_tx(caller).await?;
        let found = write::lock(&mut tx, coll, id).await;
        let _ = tx.rollback().await;
        found
    }

    async fn can_delete(&self, caller: &Caller, coll: &str, id: Key) -> ApiResult<bool> {
        let mut tx = self.db.request_tx(caller).await?;
        let found = deletable::may_delete(&mut tx, coll, id).await;
        let _ = tx.rollback().await;
        found
    }
}

impl PgItemRepository {
    /// Add to `found` the rows of `coll` the caller sees among those `select` picks by `keys`; none for no keys, without a query.
    async fn by_keys(
        &self,
        r: &Reader<'_>,
        coll: &str,
        (keys, found): (&[Key], &mut Kept),
        select: impl FnOnce(ItemRows, Vec<Key>) -> ApiResult<SelectStatement> + Send,
    ) -> ApiResult<()> {
        if keys.is_empty() {
            return Ok(());
        }
        let sel = select(ItemRows::of(r.snap, coll), keys.to_vec())?;
        let mut conn = self.db.connection().await?;
        let mut tx = begin_as(&mut conn, r.caller).await?;
        let out = fetch_kept(&mut tx, sel, found).await;
        if end_read(tx, &out).await == Ended::HalfWay {
            drop(conn.detach());
        }
        out
    }
}

/// The keys in order, each once, so that no two parts of a read hold the same one.
fn each_once(keys: &[Key]) -> Vec<Key> {
    let mut keys = keys.to_vec();
    keys.sort_unstable();
    keys.dedup();
    keys
}

pub(crate) fn table(name: &str) -> Alias {
    Alias::new(name)
}
