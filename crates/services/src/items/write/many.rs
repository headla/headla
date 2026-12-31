//! Several items made (issue #1556), changed or removed (issue #1446) by one request: the whole list is planned as one batch and
//! written in one transaction, so a request that is refused changes nothing. The refusal is the one the item would get on its own
//! (`refused_in_batch`), and the activity entries, the events and the clearing of the cache are those of any batch (`run_batch`).

use super::super::{item_not_found, ItemService};
use super::graph::{within_most_writes, Batch};
use crate::shared::crud::CrudService;
use headla_core::*;
use serde_json::Value;
use std::collections::HashSet;

impl ItemService {
    /// `POST /items/:collection` with several items (issue #1556). Returns their keys, in the order of the list.
    pub async fn create_many(
        &self,
        coll: &str,
        list: &[Value],
        caller: &Caller,
    ) -> ApiResult<Vec<Key>> {
        let batch = Batch::new(self.access().await?, caller, self.seconds());
        let c = batch.writable(coll, privileges::INSERT)?.clone();
        within_most_writes(list.len())?;
        if list.is_empty() {
            return Ok(vec![]);
        }
        let list: Vec<&Value> = list.iter().collect();
        batch.check_keys(coll, privileges::INSERT, &list)?;
        self.room_for(&c, list.len()).await?;
        self.create_all(batch, coll, &list).await
    }

    /// Plan and write the new items `list` of `coll`, whose keys are checked, as one batch.
    pub(super) async fn create_all(
        &self,
        mut batch: Batch,
        coll: &str,
        list: &[&Value],
    ) -> ApiResult<Vec<Key>> {
        let mut planned = vec![];
        for data in list {
            batch.start_item();
            planned.push(self.plan_create(&mut batch, coll, data, None).await?);
        }
        let ids = self.run_batch(batch).await?;
        let made = planned.into_iter().map(|at| ids.get(at).copied());
        made.collect::<Option<_>>()
            .ok_or_else(|| ApiError::internal("the batch made no item"))
    }

    /// Refuse `new` more items of `c` when it holds a single item: a list of several is too long, also when no item is there yet, and one
    /// more is refused beside the one that is there.
    pub(super) async fn room_for(&self, c: &Collection, new: usize) -> ApiResult<()> {
        if !c.is_single {
            return Ok(());
        }
        if new > 1 {
            return Err(ApiError::invalid_payload(format!(
                "This collection holds a single item, and the list has {new} new ones. Send one item."
            )));
        }
        if self.items.has_items(&c.collection).await? {
            return Err(ApiError::invalid_payload(
                "This collection holds a single item, which already exists. Use PATCH.",
            ));
        }
        Ok(())
    }

    /// `PATCH /items/:collection` with several items, each named by its key as the request writes it. Returns their keys, in the order of the list.
    pub async fn update_many(
        &self,
        coll: &str,
        changes: &[(String, &Value)],
        caller: &Caller,
    ) -> ApiResult<Vec<Key>> {
        let named = changes.iter().map(|(raw, _)| raw.as_str());
        let ids = self.keys(coll, named, caller).await?;
        if ids.is_empty() {
            return Ok(ids);
        }
        let mut batch = Batch::new(self.access().await?, caller, self.seconds());
        let sent: Vec<&Value> = changes.iter().map(|(_, data)| *data).collect();
        batch.check_keys(coll, privileges::UPDATE, &sent)?;
        for (id, data) in ids.iter().zip(sent) {
            batch.start_item();
            self.plan_update(&mut batch, coll, *id, data, None).await?;
        }
        self.run_batch(batch).await?;
        Ok(ids)
    }

    /// `DELETE /items/:collection` with several keys, as the request writes them. A key named twice is one item to remove.
    pub async fn delete_many(&self, coll: &str, keys: &[String], caller: &Caller) -> ApiResult<()> {
        let named = keys.iter().map(String::as_str);
        let ids = self.keys(coll, named, caller).await?;
        if ids.is_empty() {
            return Ok(());
        }
        let mut batch = Batch::new(self.access().await?, caller, self.seconds());
        let mut seen = HashSet::new();
        for id in ids.into_iter().filter(|id| seen.insert(*id)) {
            self.plan_delete(&mut batch, coll, KeyRef::Known(id))?;
        }
        self.run_batch(batch).await.map(|_| ())
    }

    /// The keys a list names, all of them read before anything is planned; a list longer than a request may write is refused.
    async fn keys(
        &self,
        coll: &str,
        named: impl ExactSizeIterator<Item = &str>,
        caller: &Caller,
    ) -> ApiResult<Vec<Key>> {
        let kind = self.known(coll, caller).await?.id_spec().key_kind();
        within_most_writes(named.len())?;
        named
            .map(|raw| kind.parse(raw).ok_or_else(item_not_found))
            .collect()
    }

    /// Plan the removal of item `id` of `coll`.
    pub(super) fn plan_delete(&self, b: &mut Batch, coll: &str, id: KeyRef) -> ApiResult<()> {
        b.writable(coll, privileges::DELETE)?;
        let audit = Audit::new_item(&b.caller, "delete", coll);
        self.plan_write(b, coll, Change::Delete(id), (vec![], vec![]), audit)?;
        Ok(())
    }
}
