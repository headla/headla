//! The update of one item, sent now or saved earlier: the draft it makes live, or a scheduled change.

use super::super::row::{payload, update_row};
use super::super::{item_event, ItemService};
use super::{graph, link_check, nests, refusal, ruled};
use crate::shared::crud::CrudService;
use headla_access::{checked_write, only_known};
use headla_core::*;
use headla_events::names;
use serde_json::Value;

/// What waited until now and is over with a change, in the same transaction. When it does not wait any more, nothing is written.
#[derive(Debug, Clone, Copy, Default)]
pub(in crate::items) struct Waited {
    /// The version of the item's draft that the change makes live (issue #1853).
    pub draft: Option<i64>,
    /// The scheduled change that this is (issue #1856).
    pub schedule: Option<i64>,
}

impl Waited {
    /// The change of `audit` ends what waited.
    fn ends_with(self, audit: &mut Audit) {
        audit.attach.draft = self.draft;
        audit.attach.schedule = self.schedule;
    }
}

impl ItemService {
    /// The update of the item and what its relation fields write, in one transaction.
    async fn update_with_relations(
        &self,
        coll: &str,
        id: Key,
        (data, waited): (&Value, Waited),
        caller: &Caller,
    ) -> ApiResult<()> {
        let mut batch = graph::Batch::new(self.access().await?, caller, self.seconds());
        batch.check_keys(coll, privileges::UPDATE, &[data])?;
        let at = self.plan_update(&mut batch, coll, id, data, None).await?;
        waited.ends_with(&mut batch.writes[at].audit);
        self.run_batch(batch).await.map(|_| ())
    }

    /// `PATCH /items/:collection/:id`.
    pub async fn update(
        &self,
        coll: &str,
        id: Key,
        data: &Value,
        caller: &Caller,
    ) -> ApiResult<()> {
        self.change(coll, id, (data, Waited::default()), caller)
            .await
    }

    /// [`update`](Self::update) with what was saved earlier, which is over with it.
    pub(in crate::items) async fn change(
        &self,
        coll: &str,
        id: Key,
        (data, waited): (&Value, Waited),
        caller: &Caller,
    ) -> ApiResult<()> {
        let a = self.access().await?;
        let c = a
            .collection(coll)
            .cloned()
            .ok_or_else(ApiError::forbidden)?;
        a.require(caller, coll, privileges::UPDATE)?;
        let obj = payload(data)?;
        let filled = checked_write(&a, &c, caller, privileges::UPDATE, obj, self.seconds())?;
        if nests(&c, obj) || link_check::names_a_link(&c, obj) || ruled::is_ruled(&c) {
            let sent = (data, waited);
            return self.update_with_relations(coll, id, sent, caller).await;
        }
        let obj = &filled.values;
        let told = |e| only_known(&a, &c, caller, e);
        let row = filled.columns(update_row(&c, obj).map_err(told)?);
        let mut audit = Audit::new(caller, "update", coll, id.to_string());
        self.carry(&mut audit, names::ITEM_UPDATED);
        waited.ends_with(&mut audit);
        let changed = (self.items.update(caller, coll, id, &row, audit).await)
            .map_err(|e| refusal::at_the_field(&a, &c, caller, privileges::UPDATE, obj, e))
            .map_err(told)?;
        if !changed {
            return Err(self
                .unchanged(&a, coll, id, caller, privileges::UPDATE)
                .await);
        }
        self.written().await;
        self.announce(item_event(names::ITEM_UPDATED, coll, id, caller));
        Ok(())
    }
}
