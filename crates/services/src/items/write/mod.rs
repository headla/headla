//! ItemService writes: create, update-or-create for single items, delete; the update of one item is in `update`.

mod earlier;
mod graph;
mod held;
mod key_check;
mod link_check;
mod link_reads;
mod links;
mod many;
pub(crate) mod nested;
mod nested_items;
pub(super) mod refusal;
mod ruled;
mod update;

use super::row::{insert_row, new_item_key, payload};
use super::{item_event, item_not_found, ItemService};
use crate::shared::crud::CrudService;
use headla_access::{checked_write, only_known, Access};
use headla_core::*;
use headla_db::Reader;
use headla_events::names;
pub(super) use held::unnamed;
use serde_json::Value;
pub(super) use update::Waited;

/// Does the payload write a field with no column (a one-to-many, many-to-many, the other side of a one-to-one), or an item
/// to make or change through a field that holds a key?
fn nests(c: &Collection, obj: &serde_json::Map<String, Value>) -> bool {
    c.fields
        .iter()
        .any(|f| obj.get(&f.field).is_some_and(|v| nested_field(f, v)))
}

/// Is `value`, written to `f`, a nested change: a field with no column, or a key that is written as an item to make or change (a
/// one-to-one)?
fn nested_field(f: &Field, value: &Value) -> bool {
    !f.has_column() || (f.field_type.is_relation() && value.is_object())
}

impl ItemService {
    /// The item and what its relation fields write, in one transaction. Returns the new id.
    async fn create_with_relations(
        &self,
        coll: &str,
        data: &Value,
        caller: &Caller,
    ) -> ApiResult<Key> {
        let batch = graph::Batch::new(self.access().await?, caller, self.seconds());
        batch.check_keys(coll, privileges::INSERT, &[data])?;
        let made = self.create_all(batch, coll, &[data]).await?;
        made.first()
            .copied()
            .ok_or_else(|| ApiError::internal("the batch made no item"))
    }

    /// `POST /items/:collection` with one object. Returns the new id.
    pub async fn create(&self, coll: &str, data: &Value, caller: &Caller) -> ApiResult<Key> {
        let a = self.access().await?;
        let c = a
            .collection(coll)
            .cloned()
            .ok_or_else(ApiError::forbidden)?;
        a.require(caller, coll, privileges::INSERT)?;
        let obj = payload(data)?;
        let filled = checked_write(&a, &c, caller, privileges::INSERT, obj, self.seconds())?;
        self.room_for(&c, 1).await?;
        if nests(&c, obj) || link_check::names_a_link(&c, obj) {
            return self.create_with_relations(coll, data, caller).await;
        }
        let told = |e| only_known(&a, &c, caller, e);
        let ruled = self.ruled_new(&c, &filled.values).map_err(told)?;
        let obj = &ruled;
        let id = new_item_key(Some(obj), &c, caller)?;
        let row = filled.columns(insert_row(&c, obj).map_err(told)?);
        let mut audit = Audit::new_item(caller, "create", coll);
        self.carry(&mut audit, names::ITEM_CREATED);
        let new_id = (self.items.insert(caller, coll, &row, id, audit).await)
            .map_err(|e| refusal::at_the_field(&a, &c, caller, privileges::INSERT, obj, e))
            .map_err(told)?;
        self.written().await;
        self.announce(item_event(names::ITEM_CREATED, coll, new_id, caller));
        Ok(new_id)
    }

    /// `PATCH /items/:collection` on a single-item collection: update the item,
    /// creating it if needed. Returns its id.
    pub async fn upsert_single(&self, coll: &str, data: &Value, caller: &Caller) -> ApiResult<Key> {
        match self.items.single_item_id(coll).await? {
            Some(id) => self.update(coll, id, data, caller).await.map(|_| id),
            None => self.create(coll, data, caller).await,
        }
    }

    /// Does [`Self::upsert_single`] make the item of `coll` now, because there is none yet?
    pub async fn makes_single(&self, coll: &str) -> ApiResult<bool> {
        Ok(self.items.single_item_id(coll).await?.is_none())
    }

    /// `DELETE /items/:collection/:id`. Many-to-one references become null (foreign keys).
    pub async fn delete(&self, coll: &str, id: Key, caller: &Caller) -> ApiResult<()> {
        let a = self.access().await?;
        a.collection(coll).ok_or_else(ApiError::forbidden)?;
        a.require(caller, coll, privileges::DELETE)?;
        let mut audit = Audit::new(caller, "delete", coll, id.to_string());
        self.carry(&mut audit, names::ITEM_DELETED);
        if !self.items.delete(caller, coll, id, audit).await? {
            return Err(self
                .unchanged(&a, coll, id, caller, privileges::DELETE)
                .await);
        }
        self.written().await;
        self.announce(item_event(names::ITEM_DELETED, coll, id, caller));
        Ok(())
    }

    /// Refuses a caller whose row policies for UPDATE leave the item out, in the words of a refused change of it (issue #1465); nothing
    /// is written.
    pub(super) async fn must_change(
        &self,
        a: &Access,
        coll: &str,
        id: Key,
        caller: &Caller,
    ) -> ApiResult<()> {
        if self.items.can_update(caller, coll, id).await? {
            return Ok(());
        }
        Err(self
            .unchanged(a, coll, id, caller, privileges::UPDATE)
            .await)
    }

    /// Why a write changed no row (issue #578): an item that is not there, or that the caller may not read, is not found (a hidden item
    /// looks like a missing one); an item the caller reads but whose row policies for `privilege` leave it out is refused with a reason.
    /// A failure while that is looked up is that failure, never a missing item (issue #734). `a` is the access the write was checked
    /// with, so the answer is built from the same snapshot as the write, even when the schema changed since (issue #813).
    async fn unchanged(
        &self,
        a: &Access,
        coll: &str,
        id: Key,
        caller: &Caller,
        privilege: &str,
    ) -> ApiError {
        self.why_unchanged(a, coll, id, caller, privilege)
            .await
            .unwrap_or_else(|failed| failed)
    }

    /// [`Self::unchanged`], with the failures of the look-up kept apart.
    async fn why_unchanged(
        &self,
        a: &Access,
        coll: &str,
        id: Key,
        caller: &Caller,
        privilege: &str,
    ) -> ApiResult<ApiError> {
        let Some(c) = a.collection(coll) else {
            return Ok(item_not_found());
        };
        if !a.can(caller, &c.collection, privileges::SELECT) {
            return Ok(item_not_found());
        }
        let reader = Reader {
            snap: &a.snap,
            caller,
        };
        Ok(match self.items.get(&reader, &c.collection, id).await? {
            Some(_) => refusal::by_row_policies(a, c, caller, privilege),
            None => item_not_found(),
        })
    }

    /// Why a batch did not commit, said as the write that failed would say it on its own (issue #734): a change that reached no row
    /// is [`Self::unchanged`], a row policy's refusal is [`refusal::at_the_field`]; anything else is as it came.
    /// It names only fields the caller may know of (issue #1428).
    async fn refused_in_batch(&self, b: &graph::Batch, failed: Failed) -> ApiError {
        let Some(w) = failed.at.and_then(|at| b.writes.get(at)) else {
            return failed.error;
        };
        let Some(c) = b.access.collection(&w.collection) else {
            return failed.error;
        };
        let privilege = w.change.privilege();
        let said = match (&failed.error, &w.change) {
            (ApiError::NotFound(_), Change::Update(id) | Change::Delete(id)) => {
                // A row that the batch itself made is gone with it, so there is nothing to look up.
                let Some(id) = id.known() else {
                    return failed.error;
                };
                self.unchanged(&b.access, &w.collection, id, &b.caller, privilege)
                    .await
            }
            (ApiError::ForbiddenBecause(_), _) => {
                let sent = refusal::sent(w);
                refusal::at_the_field(&b.access, c, &b.caller, privilege, &sent, failed.error)
            }
            _ => failed.error,
        };
        only_known(&b.access, c, &b.caller, said)
    }
}

#[cfg(test)]
#[path = "relation_writes_tests.rs"]
mod relation_writes_tests;

#[cfg(test)]
#[path = "one_to_one_tests.rs"]
mod one_to_one_tests;

#[cfg(test)]
#[path = "at_the_field_tests.rs"]
mod at_the_field_tests;

#[cfg(test)]
#[path = "refused_batch_tests.rs"]
mod refused_batch_tests;

#[cfg(test)]
#[path = "related_key_tests.rs"]
mod related_key_tests;

#[cfg(test)]
#[path = "many_tests.rs"]
mod many_tests;

#[cfg(test)]
#[path = "many_links_tests.rs"]
mod many_links_tests;
#[cfg(test)]
#[path = "many_one_to_one_tests.rs"]
mod many_one_to_one_tests;

#[cfg(test)]
#[path = "unnamed_tests.rs"]
mod unnamed_tests;

#[cfg(test)]
#[path = "locked_links_tests.rs"]
mod locked_links_tests;

#[cfg(test)]
#[path = "hidden_fields_tests.rs"]
mod hidden_fields_tests;
#[cfg(test)]
#[path = "nested_files_tests.rs"]
mod nested_files_tests;
