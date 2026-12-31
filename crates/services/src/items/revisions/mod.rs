//! Revisions of items (issue #26): the versions of an item (who, when, the row, what changed), the comparison of them in the admin, and putting one
//! back. Who may see or change what follows the grants and row policies of the collection: a revision is shown only to a caller who may read the
//! collection and the item, only with the columns the caller may read, and it is put back through the ordinary update, so the caller's write
//! grants, the row policy and the validation apply and the restore is itself a new version. Drafts and scheduled changes are in `drafts` and
//! `schedules`, and what happens when the time of a change has come in `due`.

mod drafts;
mod due;
mod schedules;

use super::write::unnamed;
use super::ItemService;
use crate::shared::context::Context;
use crate::shared::crud::CrudService;
use headla_access::{allowed_columns, only_seen, visible, Access};
use headla_core::items::revisions::{restorable, Revision};
use headla_core::*;
use headla_db::{Repositories, RevisionRepository};
use serde_json::Value;
use std::sync::Arc;

pub use schedules::MOST_DUE;

/// The most revisions one request lists.
pub const MOST_LISTED: i64 = 200;

#[derive(Clone)]
pub struct RevisionService {
    ctx: Arc<Context>,
    items: ItemService,
    repo: Arc<dyn RevisionRepository>,
    given: Option<Arc<Access>>,
}

crate::opaque_debug!(RevisionService);

impl CrudService for RevisionService {
    fn ctx(&self) -> &Context {
        &self.ctx
    }

    fn given_access(&self) -> Option<Arc<Access>> {
        self.given.clone()
    }
}

/// The revision service, wired to its repository.
pub(crate) fn build(ctx: &Arc<Context>, repos: &Repositories) -> RevisionService {
    RevisionService {
        ctx: ctx.clone(),
        items: super::build(ctx, repos),
        repo: repos.revisions.clone(),
        given: None,
    }
}

fn no_such_version() -> ApiError {
    ApiError::not_found("Version not found.")
}

/// The access and the collection that a change of an item was checked with.
pub(crate) type Checked = (Arc<Access>, Collection);

/// What came of writing fields that were saved earlier (a version, a draft, a scheduled change), as `caller` is told it: they did not send
/// those fields, so a refusal names no field they may not read, nor the value it holds (issue #1524).
pub(crate) fn written_back<T>(
    (a, c): &Checked,
    caller: &Caller,
    done: ApiResult<T>,
) -> ApiResult<T> {
    only_seen(a, c, caller, unnamed(done))
}

/// The revision with only the fields in `seen` (the columns the caller may read).
fn trimmed(mut r: Revision, seen: &Collection) -> Revision {
    let keep = |v: &Value| drafts::only_readable(v, seen);
    (r.data, r.before, r.after) = (keep(&r.data), keep(&r.before), keep(&r.after));
    r
}

impl RevisionService {
    /// The collection, after the caller's `privilege` on it and on the item are checked (an item a row policy hides is not found;
    /// one the caller reads and may not change is refused as a change of it is).
    async fn checked(
        &self,
        coll: &str,
        id: Key,
        privilege: &str,
        caller: &Caller,
    ) -> ApiResult<Checked> {
        let a = self.access().await?;
        let c = a
            .collection(coll)
            .cloned()
            .ok_or_else(ApiError::forbidden)?;
        a.require(caller, coll, privilege)?;
        let only_key = Query {
            fields: vec!["id".into()],
            ..Query::default()
        };
        self.items.get(coll, id, &only_key, caller).await?;
        // To change an item the row policies have to allow it too (a published item of someone else may be read and not changed).
        if privilege == "update" {
            self.items.must_change(&a, coll, id, caller).await?;
        }
        Ok((a, c))
    }

    /// As [`checked`](Self::checked) for what is read about the changes to an item (its versions, its draft, its schedules): the caller has to be
    /// able to read the item (the columns they may read are all that is shown) and to change it, so a visitor who may read a public item, or a person
    /// whose row policy lets them read it and not change it, does not see who edited it, when, or what waits unpublished.
    async fn reading(&self, coll: &str, id: Key, caller: &Caller) -> ApiResult<Checked> {
        self.checked(coll, id, "update", caller).await
    }

    /// The revisions of an item, newest first, with the columns the caller may read.
    pub async fn list(
        &self,
        coll: &str,
        id: Key,
        page: (i64, i64),
        caller: &Caller,
    ) -> ApiResult<Vec<Revision>> {
        let (a, c) = self.reading(coll, id, caller).await?;
        let seen = visible(&a.snap, &c, caller, "select");
        let (limit, offset) = (page.0.clamp(1, MOST_LISTED), page.1.max(0));
        let found = self.repo.list(coll, id, limit, offset).await?;
        Ok(found.into_iter().map(|r| trimmed(r, &seen)).collect())
    }

    /// One version of an item, with the columns the caller may read.
    pub async fn get(
        &self,
        coll: &str,
        id: Key,
        version: i32,
        caller: &Caller,
    ) -> ApiResult<Revision> {
        let (a, c) = self.reading(coll, id, caller).await?;
        let found = self
            .repo
            .get(coll, id, version)
            .await?
            .ok_or_else(no_such_version)?;
        Ok(trimmed(found, &visible(&a.snap, &c, caller, "select")))
    }

    /// The fields a restore of `version` writes: the ones it had, without the key, the fields Headla fills in, the columns the caller may
    /// not write and the fields the collection no longer has (issue #1539); what the write of them answers goes through [`written_back`].
    /// Refused for a caller who may not change the item.
    pub(crate) async fn to_restore(
        &self,
        coll: &str,
        id: Key,
        version: i32,
        caller: &Caller,
    ) -> ApiResult<(Checked, Value)> {
        let (a, c) = self.checked(coll, id, "update", caller).await?;
        let found = self
            .repo
            .get(coll, id, version)
            .await?
            .ok_or_else(no_such_version)?;
        let own: Vec<String> = c
            .fields
            .iter()
            .filter(|f| !f.is_auto() && f.has_column())
            .map(|f| f.field.clone())
            .collect();
        let writable = allowed_columns(&a.snap, caller, coll, "update");
        let data = restorable(&found.data, &own, writable.as_deref());
        Ok(((a, c), data))
    }

    /// Put a version back: the fields of [`to_restore`](Self::to_restore) are written to the item as an ordinary update by the caller. A
    /// version of a file goes back through [`FileService::restore`](crate::FileService::restore).
    pub async fn restore(
        &self,
        coll: &str,
        id: Key,
        version: i32,
        caller: &Caller,
    ) -> ApiResult<()> {
        let (checked, data) = self.to_restore(coll, id, version, caller).await?;
        let done = self.items.update(coll, id, &data, caller).await;
        written_back(&checked, caller, done)
    }

    /// Keep the newest `keep` versions of every item; how many were forgotten (0 keeps all of them).
    pub async fn prune(&self, keep: u32) -> ApiResult<u64> {
        if keep == 0 {
            return Ok(0);
        }
        self.repo.prune(keep).await
    }
}

#[cfg(test)]
#[path = "revisions_tests.rs"]
mod tests;
