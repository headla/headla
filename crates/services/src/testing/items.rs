//! Fake item repository.

use super::{push, FakeRevisions, Log};
use async_trait::async_trait;
use headla_core::*;
use headla_db::*;
use serde_json::{json, Map, Value};
use std::sync::{Arc, Mutex, MutexGuard};

/// One stored item: (collection, id, values).
pub type FakeRow = (String, Key, Map<String, Value>);

/// Items in memory; RLS is not simulated. A read keeps of its rows what the real one keeps.
pub struct FakeItems {
    pub rows: Mutex<Vec<FakeRow>>,
    /// Every read of targets by key that was asked for: `collection [ids]`.
    pub target_reads: Mutex<Vec<String>>,
    /// Every read of link rows that was asked for: `collection.column [keys]`.
    pub link_reads: Mutex<Vec<String>>,
    /// How many batches were applied (a batch commits or fails as a whole).
    pub batches: Mutex<usize>,
    /// When set, every read of one item fails as a database error would.
    pub fail_get: std::sync::atomic::AtomicBool,
    log: Log,
    /// Where the scheduled change is that a change of an item ends.
    revisions: Arc<FakeRevisions>,
}

/// Keys written as a list of numbers and UUIDs, the way the reads of the fake are recorded: `[1, 2]`.
fn list_of(keys: &[Key]) -> String {
    let parts: Vec<String> = keys.iter().map(|k| k.to_string()).collect();
    format!("[{}]", parts.join(", "))
}

/// What a read keeps of the rows it found.
fn kept<'a>(rows: impl Iterator<Item = &'a FakeRow>, keep: &Keep) -> ApiResult<Vec<Item>> {
    let mut kept = Kept::new(keep.clone());
    for row in rows {
        kept.add(row.2.clone())?;
    }
    Ok(kept.into_rows())
}

impl FakeItems {
    pub fn new(log: Log, revisions: Arc<FakeRevisions>) -> Self {
        FakeItems {
            rows: Mutex::default(),
            target_reads: Mutex::default(),
            link_reads: Mutex::default(),
            batches: Mutex::default(),
            fail_get: Default::default(),
            log,
            revisions,
        }
    }
    fn values(row: &Row) -> Map<String, Value> {
        row.iter()
            .map(|(f, v)| match v {
                ColumnValue::Value(v) => (f.field.clone(), Value::clone(v)),
                other => (f.field.clone(), json!(format!("{other:?}"))),
            })
            .collect()
    }
}

impl FakeItems {
    /// The writes of a batch, in order (the caller of `apply` undoes them when one fails); a failure names its write.
    async fn run(&self, caller: &Caller, writes: &[Write]) -> Result<Vec<Key>, Failed> {
        let mut made: Vec<Key> = vec![];
        for (at, w) in writes.iter().enumerate() {
            let id = self
                .one(caller, w, &made)
                .await
                .map_err(|e| Failed::at(at, e))?;
            made.push(id);
        }
        Ok(made)
    }

    /// The item as it is now.
    fn stored(&self, coll: &str, id: Key) -> ApiResult<Option<Item>> {
        let rows = self.locked()?;
        let found = rows.iter().find(|r| r.0 == coll && r.1 == id);
        Ok(found.map(|r| r.2.clone()))
    }

    fn locked(&self) -> ApiResult<MutexGuard<'_, Vec<FakeRow>>> {
        self.rows
            .lock()
            .map_err(|e| ApiError::internal(e.to_string()))
    }

    /// One write of a batch, whose row is worked out from the stored item where it has to be; returns the key it made or changed.
    async fn one(&self, caller: &Caller, w: &Write, made: &[Key]) -> ApiResult<Key> {
        let mut row = w.row.clone();
        for (f, at) in &w.refs {
            let key = KeyRef::Made(*at).key(made)?;
            row.push((f.clone(), ColumnValue::Value(key.to_value().into())));
        }
        if let Some(recalc) = &w.recalc {
            let stored = match &w.change {
                Change::Update(id) => self.stored(&w.collection, id.key(made)?)?,
                _ => None,
            };
            row = recalc.row(stored.as_ref(), &row)?;
        }
        let id = match &w.change {
            Change::Insert(id) => {
                self.insert(caller, &w.collection, &row, *id, w.audit.clone())
                    .await?
            }
            Change::Update(id) => {
                let id = id.key(made)?;
                let ok = self
                    .update(caller, &w.collection, id, &row, w.audit.clone())
                    .await?;
                if !ok {
                    return Err(ApiError::not_found("Item not found."));
                }
                id
            }
            Change::Delete(id) => {
                let id = id.key(made)?;
                if !self
                    .delete(caller, &w.collection, id, w.audit.clone())
                    .await?
                {
                    return Err(ApiError::not_found("Item not found."));
                }
                id
            }
        };
        Ok(id)
    }
}

#[async_trait]
impl ItemRepository for FakeItems {
    async fn list(&self, _r: &Reader<'_>, c: &Collection, q: &Query) -> ApiResult<Page> {
        let rows = self.locked()?;
        let found = rows.iter().filter(|r| r.0 == c.collection);
        Ok(Page {
            found: Found::Rows(kept(found, &Keep::answer(c, q))?),
            count: json!({}),
            next: None,
        })
    }
    async fn get(&self, _r: &Reader<'_>, coll: &str, id: Key) -> ApiResult<Option<Item>> {
        if self.fail_get.load(std::sync::atomic::Ordering::SeqCst) {
            return Err(ApiError::internal("the read failed"));
        }
        self.stored(coll, id)
    }
    async fn by_ids(
        &self,
        _r: &Reader<'_>,
        coll: &str,
        (ids, keep): (&[Key], &Keep),
    ) -> ApiResult<Vec<Item>> {
        if let Ok(mut reads) = self.target_reads.lock() {
            reads.push(format!("{coll} {}", list_of(ids)));
        }
        let rows = self.locked()?;
        let found = rows.iter().filter(|r| r.0 == coll && ids.contains(&r.1));
        kept(found, keep)
    }
    async fn linked(
        &self,
        _r: &Reader<'_>,
        coll: &str,
        (column, most): (&str, Option<u64>),
        (keys, keep): (&[Key], &Keep),
    ) -> ApiResult<Vec<Item>> {
        if let Ok(mut reads) = self.link_reads.lock() {
            reads.push(format!("{coll}.{column} {}", list_of(keys)));
        }
        let rows = self.locked()?;
        let found = rows
            .iter()
            .filter(|r| {
                r.0 == coll
                    && r.2
                        .get(column)
                        .and_then(Key::read_value)
                        .is_some_and(|k| keys.contains(&k))
            })
            .take(
                most.and_then(|n| usize::try_from(n).ok())
                    .unwrap_or(usize::MAX),
            );
        kept(found, keep)
    }
    async fn apply(&self, caller: &Caller, writes: &[Write]) -> Result<Vec<Key>, Failed> {
        let before = self
            .rows
            .lock()
            .map(|r| r.clone())
            .map_err(|e| ApiError::internal(e.to_string()))?;
        let logged = self.log.lock().map(|l| l.len()).unwrap_or_default();
        let done = self.run(caller, writes).await;
        if done.is_err() {
            if let Ok(mut rows) = self.rows.lock() {
                *rows = before;
            }
            if let Ok(mut l) = self.log.lock() {
                l.truncate(logged);
            }
        } else if let Ok(mut n) = self.batches.lock() {
            *n += 1;
        }
        done
    }
    async fn insert(
        &self,
        _c: &Caller,
        coll: &str,
        row: &Row,
        id: Option<Key>,
        mut audit: Audit,
    ) -> ApiResult<Key> {
        let mut rows = self.locked()?;
        let new_id = id.unwrap_or(Key::Number(
            rows.iter()
                .filter(|r| r.0 == coll)
                .filter_map(|r| r.1.number())
                .max()
                .unwrap_or(0)
                + 1,
        ));
        let mut values = Self::values(row);
        values.insert("id".into(), new_id.to_value());
        rows.push((coll.into(), new_id, values));
        audit.item.get_or_insert_with(|| new_id.to_string());
        push(&self.log, audit);
        Ok(new_id)
    }
    async fn update(
        &self,
        _c: &Caller,
        coll: &str,
        id: Key,
        row: &Row,
        mut audit: Audit,
    ) -> ApiResult<bool> {
        let mut rows = self.locked()?;
        let Some(r) = rows.iter_mut().find(|r| r.0 == coll && r.1 == id) else {
            return Ok(false);
        };
        if let Some(id) = audit.attach.schedule {
            self.revisions.done(id)?;
        }
        r.2.extend(Self::values(row));
        audit.item.get_or_insert_with(|| id.to_string());
        push(&self.log, audit);
        Ok(true)
    }
    async fn delete(&self, _c: &Caller, coll: &str, id: Key, mut audit: Audit) -> ApiResult<bool> {
        let mut rows = self.locked()?;
        let before = rows.len();
        rows.retain(|r| !(r.0 == coll && r.1 == id));
        let removed = rows.len() < before;
        if removed {
            audit.item.get_or_insert_with(|| id.to_string());
            push(&self.log, audit);
        }
        Ok(removed)
    }
    async fn has_items(&self, coll: &str) -> ApiResult<bool> {
        let rows = self.locked()?;
        Ok(rows.iter().any(|r| r.0 == coll))
    }
    async fn can_update(&self, _: &Caller, _: &str, _: Key) -> ApiResult<bool> {
        Ok(true)
    }
    async fn can_delete(&self, _: &Caller, _: &str, _: Key) -> ApiResult<bool> {
        Ok(true)
    }
    async fn single_item_id(&self, coll: &str) -> ApiResult<Option<Key>> {
        let rows = self.locked()?;
        Ok(rows.iter().find(|r| r.0 == coll).map(|r| r.1))
    }
}
