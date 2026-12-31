//! A fake revision repository: versions, drafts and schedules kept in memory. The fake items repository does not write revisions.

use super::locked;
use async_trait::async_trait;
use headla_core::items::revisions::{Draft, Failure, Kept, Revision, Schedule, SCHEDULE_OVER};
use headla_core::*;
use headla_db::{Plan, RevisionRepository};
use std::sync::Mutex;

#[derive(Default)]
pub struct FakeRevisions {
    pub revisions: Mutex<Vec<Revision>>,
    pub drafts: Mutex<Vec<Draft>>,
    pub schedules: Mutex<Vec<Schedule>>,
}

#[async_trait]
impl RevisionRepository for FakeRevisions {
    async fn list(
        &self,
        coll: &str,
        item: Key,
        limit: i64,
        offset: i64,
    ) -> ApiResult<Vec<Revision>> {
        let mut found: Vec<Revision> = locked(&self.revisions)?
            .iter()
            .filter(|r| r.collection == coll && r.item == item)
            .cloned()
            .collect();
        found.sort_by_key(|r| -r.version);
        Ok(found
            .into_iter()
            .skip(offset.max(0) as usize)
            .take(limit.max(0) as usize)
            .collect())
    }

    async fn get(&self, coll: &str, item: Key, version: i32) -> ApiResult<Option<Revision>> {
        Ok(locked(&self.revisions)?
            .iter()
            .find(|r| r.collection == coll && r.item == item && r.version == version)
            .cloned())
    }

    async fn prune(&self, _keep: u32) -> ApiResult<u64> {
        Ok(0)
    }

    async fn draft(&self, coll: &str, item: Key) -> ApiResult<Option<Draft>> {
        Ok(locked(&self.drafts)?
            .iter()
            .find(|d| d.collection == coll && d.item == item)
            .cloned())
    }

    async fn put_draft(
        &self,
        coll: &str,
        item: Key,
        kept: &Kept,
        user: Option<&str>,
    ) -> ApiResult<Draft> {
        let mut all = locked(&self.drafts)?;
        let version = all.iter().map(|d| d.version).max().unwrap_or(0) + 1;
        let at = all
            .iter()
            .position(|d| d.collection == coll && d.item == item);
        let mut merged = kept.fields.clone();
        let mut presets = kept.presets.clone();
        // What was sent before stays, unless it is sent again now.
        let before = at.map(|i| (all[i].data.as_object().cloned(), all[i].presets.clone()));
        if let (Some(m), Some((Some(old), filled))) = (merged.as_object_mut(), before) {
            for (field, value) in old.into_iter().filter(|(f, _)| !filled.contains(f)) {
                if presets.contains(&field) || !m.contains_key(&field) {
                    presets.retain(|p| *p != field);
                    m.insert(field, value);
                }
            }
        }
        let previous_version = at.map(|i| all[i].version);
        let draft = Draft {
            collection: coll.into(),
            item,
            version,
            data: merged,
            presets,
            previous_version,
            user: user.map(String::from),
            updated_at: "2026-11-29T10:00:00Z".into(),
            hidden: false,
        };
        match at {
            Some(i) => all[i] = draft.clone(),
            None => all.push(draft.clone()),
        }
        Ok(draft)
    }

    async fn drop_draft(&self, coll: &str, item: Key) -> ApiResult<bool> {
        let mut all = locked(&self.drafts)?;
        let before = all.len();
        all.retain(|d| !(d.collection == coll && d.item == item));
        Ok(all.len() < before)
    }

    async fn add_schedule(
        &self,
        coll: &str,
        item: Key,
        plan: Plan<'_>,
        user: Option<&str>,
    ) -> ApiResult<Schedule> {
        let mut all = locked(&self.schedules)?;
        let made = Schedule {
            id: all.len() as i64 + 1,
            collection: coll.into(),
            item,
            run_at: headla_core::time::iso_of(plan.0),
            action: plan.1.into(),
            changes: plan.2.fields.clone(),
            presets: plan.2.presets.clone(),
            draft_version: plan.3,
            user: user.map(String::from),
            created_at: "2026-11-29T10:00:00Z".into(),
            state: "pending".into(),
            error: None,
            error_fields: vec![],
            tries: 0,
        };
        all.push(made.clone());
        Ok(made)
    }

    async fn schedules(&self, coll: &str, item: Key) -> ApiResult<Vec<Schedule>> {
        Ok(locked(&self.schedules)?
            .iter()
            .filter(|s| s.collection == coll && s.item == item)
            .cloned()
            .collect())
    }

    async fn cancel_schedule(&self, coll: &str, item: Key, id: i64) -> ApiResult<bool> {
        let mut all = locked(&self.schedules)?;
        let found = all
            .iter_mut()
            .find(|s| s.id == id && s.collection == coll && s.item == item && s.state == "pending");
        Ok(found.map(|s| s.state = "cancelled".into()).is_some())
    }

    /// Every change that waits is due.
    async fn next_due(&self, tried: &[i64]) -> ApiResult<Option<Schedule>> {
        let mut all = locked(&self.schedules)?;
        let waiting = all.iter_mut().filter(|s| s.state == "pending");
        let next = waiting.filter(|s| !tried.contains(&s.id));
        Ok(next.min_by_key(|s| s.tries).map(|s| {
            s.tries += 1;
            s.clone()
        }))
    }

    async fn fail_schedule(
        &self,
        s: &Schedule,
        _drafted: &[String],
        failure: &Failure,
    ) -> ApiResult<bool> {
        self.end(s.id, "failed", failure.clone())
    }
}

impl FakeRevisions {
    /// The change `id` is made: refused when it does not wait any more.
    pub(super) fn done(&self, id: i64) -> ApiResult<()> {
        match self.end(id, "done", Failure::default())? {
            true => Ok(()),
            false => Err(ApiError::conflict(SCHEDULE_OVER)),
        }
    }

    /// End the change `id`; false when it was over already.
    fn end(&self, id: i64, state: &str, failure: Failure) -> ApiResult<bool> {
        let mut all = locked(&self.schedules)?;
        let waits = all.iter_mut().find(|s| s.id == id && s.state == "pending");
        let Some(s) = waits else {
            return Ok(false);
        };
        s.state = state.into();
        s.error = Some(failure.reason).filter(|why| !why.is_empty());
        s.error_fields = failure.fields;
        Ok(true)
    }
}
