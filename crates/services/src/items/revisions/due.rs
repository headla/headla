//! The scheduled changes whose time has come (issue #26), each made as the person who set it: someone who has lost the right since, or an item a row
//! policy now hides from them, ends the schedule as failed with the reason, and nothing is written. The change of the item, the end of its schedule
//! and, for a publish, the removal of the draft are one transaction, so a server that stops in the middle leaves a change that waits and has
//! done nothing, and two servers never make the same one (issue #1856).

use super::drafts::no_draft;
use super::schedules::MOST_DUE;
use super::RevisionService;
use crate::items::write::Waited;
use crate::shared::crud::CrudService;
use headla_access::{fields_named, Access};
use headla_core::items::revisions::{
    Failure, Schedule, ScheduleAction, DRAFT_CHANGED, DRAFT_CHANGED_SINCE_SET, MOST_TRIES,
    TRIED_TOO_OFTEN, UNTOLD_REASON,
};
use headla_core::*;
use std::sync::Arc;

impl RevisionService {
    /// This service for one change that is checked with `access` from its start to its end, also where it is written to the item.
    fn with_access(&self, access: Arc<Access>) -> RevisionService {
        RevisionService {
            items: self.items.with_access(access.clone()),
            given: Some(access),
            ..self.clone()
        }
    }

    /// Do one scheduled change as the person who set it. Every right and name of it is checked with `rights` and with nothing read later, so
    /// [`still_the_model`](Self::still_the_model) can tell whether a refusal counts (issue #2014).
    async fn run_one(&self, s: &Schedule, rights: &ApiResult<Arc<Access>>) -> ApiResult<()> {
        let who = s.user.as_deref().filter(|u| !u.starts_with("token:"));
        let who = who.ok_or_else(|| {
            ApiError::conflict("Only a signed-in person can set a change that runs later.")
        })?;
        let rights = rights.clone()?;
        let caller = rights.caller_for(who);
        let run = self.with_access(rights);
        match ScheduleAction::parse(&s.action) {
            Some(ScheduleAction::Publish) => run.run_publish(s, &caller).await,
            Some(ScheduleAction::Change) => run.run_change(s, &caller).await,
            None => Err(ApiError::internal(
                "a schedule has an action that is not known",
            )),
        }
    }

    /// Publish the version of the draft that the schedule was set for (issue #1853). A draft that has another one, or is gone, stays as it is.
    async fn run_publish(&self, s: &Schedule, caller: &Caller) -> ApiResult<()> {
        let changed = || ApiError::conflict(DRAFT_CHANGED_SINCE_SET);
        let seen = s.draft_version.ok_or_else(changed)?;
        let done = self
            .publish_for(&s.collection, s.item, (seen, Some(s.id)), caller)
            .await;
        done.map_err(|e| {
            if e == no_draft() || e == ApiError::conflict(DRAFT_CHANGED) {
                return changed();
            }
            e
        })
    }

    async fn run_change(&self, s: &Schedule, caller: &Caller) -> ApiResult<()> {
        let checked = self
            .checked(&s.collection, s.item, "update", caller)
            .await?;
        let waited = Waited {
            draft: None,
            schedule: Some(s.id),
        };
        let saved = (&s.changes, s.presets.as_slice(), waited);
        self.write_saved(&checked, s.item, saved, caller).await
    }

    /// Do every change that is due, one after the other; how many ended (a failed one is marked failed with its reason). Each is read just before
    /// it is made, so a run that stops leaves the others as they were. One that the database undoes, or whose end cannot be written, is not made:
    /// it still waits, the others have their turn, and the next run takes it up again (issue #1856). Each query of a change has the time limit of
    /// one of a request, so a change that waits for a lock does not hold the run.
    pub async fn run_due(&self) -> ApiResult<usize> {
        let (mut tried, mut ended) = (vec![], 0);
        for _ in 0..MOST_DUE {
            let Some(s) = self.repo.next_due(&tried).await? else {
                break;
            };
            tried.push(s.id);
            match headla_db::in_request(self.end(&s)).await {
                Ok(here) => ended += usize::from(here),
                Err(e) => {
                    let why = headla_core::log::safe(&e.for_log());
                    tracing::warn!(schedule = s.id, collection = %s.collection, reason = %why, tries = s.tries, "a scheduled change could not be made or ended now; the next run tries again");
                }
            }
        }
        Ok(ended)
    }

    /// Do the change `s`, or keep why it failed; whether it ended here, and not in another run or because somebody cancelled it. One that was
    /// refused by a data model that is over still waits, and so does one whose collection or field got another name
    /// ([`RevisionRepository::fail_schedule`]). An error that passes by itself is no refusal: the change has done nothing and still waits, but
    /// not for more than [`MOST_TRIES`] runs. So it does when the data model of now cannot be read for such an error.
    async fn end(&self, s: &Schedule) -> ApiResult<bool> {
        if s.tries > MOST_TRIES {
            tracing::warn!(schedule = s.id, collection = %s.collection, "a scheduled change was given up after many tries");
            let given_up = Failure {
                reason: TRIED_TOO_OFTEN.into(),
                fields: vec![],
            };
            return self.repo.fail_schedule(s, &[], &given_up).await;
        }
        let drafted = self.drafted(s).await?;
        let rights = self.access().await;
        let Err(e) = self.run_one(s, &rights).await else {
            return Ok(true);
        };
        if e.passes() {
            return Err(e);
        }
        let checked_with = match self.still_the_model(rights).await {
            Ok(None) => {
                tracing::info!(schedule = s.id, collection = %s.collection, "the data model changed while a scheduled change was made; the next run tries again");
                return Ok(false);
            }
            Err(away) if away.passes() => return Err(away),
            Ok(Some(a)) => Ok(a),
            Err(away) => Err(away),
        };
        // The reason that is kept is shown to people, so what it may not say is for the log.
        if let Some(why) = e.unseen_reason() {
            let why = headla_core::log::safe(why);
            tracing::warn!(schedule = s.id, collection = %s.collection, reason = %why, "a scheduled change was refused");
        }
        let failure = failure(s, &e, checked_with);
        self.repo.fail_schedule(s, &drafted, &failure).await
    }

    /// The names of the fields that a publish makes live, as its draft has them now; none for a change, which names its fields itself.
    async fn drafted(&self, s: &Schedule) -> ApiResult<Vec<String>> {
        if s.draft_version.is_none() {
            return Ok(vec![]);
        }
        let draft = self.repo.draft(&s.collection, s.item).await?;
        let fields = draft.as_ref().and_then(|d| d.data.as_object());
        Ok(fields.into_iter().flat_map(|f| f.keys().cloned()).collect())
    }

    /// The `rights` that a refused change was checked with, when the database still has the data model of them. None when it has another one: the
    /// change was checked with a model that is over, perhaps one that the cache kept a moment too long, so its refusal says nothing (issue #1931).
    async fn still_the_model(
        &self,
        rights: ApiResult<Arc<Access>>,
    ) -> ApiResult<Option<Arc<Access>>> {
        let rights = rights?;
        let now = self.ctx.stored_access().await?;
        Ok(now.snap.has_the_model_of(&rights.snap).then_some(rights))
    }
}

/// What is kept of the refusal `e` of the change `s`: the message (an internal one is not shown, only that it was one) and its fields, found by the
/// names of the data model that it was `checked_with`. One that is deleted or gets another name before the failure is kept is seen there
/// ([`RevisionRepository::fail_schedule`]). When the rights cannot be read, nobody can say which fields it speaks of, so a general reason is kept and
/// the log gets the refusal without its message, which can hold a value ([`ApiError::for_log`]): the change still ends, and the others of the run
/// still have their turn (issue #1641).
fn failure(s: &Schedule, e: &ApiError, checked_with: ApiResult<Arc<Access>>) -> Failure {
    let rights = match checked_with {
        Ok(rights) => rights,
        Err(away) => {
            let safe = |e: &ApiError| headla_core::log::safe(&e.for_log());
            let (why, away) = (safe(e), safe(&away));
            tracing::warn!(schedule = s.id, collection = %s.collection, reason = %why, error = %away, "the rights could not be read to keep why a scheduled change was refused");
            return Failure {
                reason: UNTOLD_REASON.into(),
                fields: vec![],
            };
        }
    };
    let c = rights.collection(&s.collection).cloned();
    let mut fields = fields_named(&c.unwrap_or_default(), e);
    fields.sort();
    fields.dedup();
    Failure {
        reason: e.public_message().chars().take(300).collect(),
        fields,
    }
}
