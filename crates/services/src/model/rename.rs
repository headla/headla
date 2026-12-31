//! Renaming the key of a collection or a field (issue #2): the checks, what is shown before, and the change in one transaction of
//! the schema repository. Afterwards the cache is cleared and the permission engine is rebuilt here and in every other instance.

use super::SchemaService;
use crate::shared::clock::now_secs;
use crate::shared::crud::CrudService;
use crate::shared::saved::save_permissions;
use headla_access::column_forbidden;
use headla_core::model::aliases::{self, Parts, Translated};
use headla_core::model::rename::{self, apply, Change, Impact, MOST_ALIAS_DAYS};
use headla_core::*;

/// How a rename is asked for.
#[derive(Debug, Clone, Copy)]
pub struct Request {
    /// Days the old key keeps working (0: it stops at once; at most a year).
    pub alias_days: u32,
}

/// The old keys of renamed collections and fields that still work, as of the moment they were asked for.
pub struct OldKeys(std::sync::Arc<headla_access::Access>, i64);

crate::opaque_debug!(OldKeys);

impl OldKeys {
    /// Does the request name an old key at all? Nobody is asked who sent it: a request that names none needs no caller.
    pub fn named(&self, parts: Parts<'_>) -> bool {
        self.all(parts).is_some()
    }

    /// The request as it reads with the new keys to `caller`: an old key of what they may not use stays as it was sent (issue #1429).
    pub fn read(&self, parts: Parts<'_>, caller: &Caller) -> OldKeysRead {
        let read = aliases::read(&self.0.snap, parts, self.1, &|makes, coll, field| {
            self.0.may_name(caller, makes, coll, field)
        });
        let why = |a: KeyAlias| {
            let why = column_forbidden(&a.new_key, &a.collection).to_string();
            (a.old_key, why)
        };
        OldKeysRead {
            now: read.now,
            withheld: read.refused.into_iter().map(why).collect(),
        }
    }

    /// The single-item collection (its current key) whose one item the request writes with a `PATCH` to the collection's own address. Such a
    /// request makes the item when it is not there yet, and is then read as a `POST` (issue #1460).
    pub fn single(&self, parts: Parts<'_>) -> Option<String> {
        let path = self.all(parts)?.path;
        let c = self.0.collection(path.strip_prefix("/items/")?)?;
        (parts.0 == "PATCH" && c.is_single).then(|| c.collection.clone())
    }

    /// The request with every old key read, whoever sent it.
    fn all(&self, parts: Parts<'_>) -> Option<Translated> {
        aliases::translate(&self.0.snap, parts, self.1, &|_, _, _| true)
    }
}

/// A request read through the old keys for one caller.
#[derive(Debug, Default)]
pub struct OldKeysRead {
    /// The request with the new keys; None when it names no old key the caller may use.
    pub now: Option<Translated>,
    /// For the log only: each old key of a field that stayed as it was sent, in the whole request or in a part of it, with the reason.
    pub withheld: Vec<(String, String)>,
}

fn now() -> i64 {
    i64::try_from(now_secs()).unwrap_or(0)
}

impl SchemaService {
    /// The old keys that still work, when there are any: a request is read through them with [`OldKeys::read`].
    pub async fn old_keys(&self) -> ApiResult<Option<OldKeys>> {
        let a = self.access().await?;
        let at = now();
        Ok(a.snap
            .aliases
            .iter()
            .any(|k| k.active(at))
            .then(|| OldKeys(a, at)))
    }

    /// What the rename would touch, without making it (needs `headla:schema` update).
    pub async fn rename_impact(&self, change: Change, acc: &Caller) -> ApiResult<Impact> {
        let a = self.require(acc, "headla:schema", "update").await?;
        rename::check(&a.snap, &change, now())?;
        Ok(rename::impact(&a.snap, &change))
    }

    /// Rename the key. The table or column, every row that names it, the policies and the old key that keeps working change together,
    /// or nothing changes. Returns what the rename touched.
    pub async fn rename(
        &self,
        change: Change,
        request: Request,
        acc: &Caller,
    ) -> ApiResult<Impact> {
        let a = self.require(acc, "headla:schema", "update").await?;
        if request.alias_days > MOST_ALIAS_DAYS {
            return Err(ApiError::field(
                "alias_days",
                format!("The old key can keep working for at most {MOST_ALIAS_DAYS} days."),
            ));
        }
        let at = now();
        rename::check(&a.snap, &change, at)?;
        let until = (request.alias_days > 0).then(|| at + i64::from(request.alias_days) * 86_400);
        let after = apply(&a.snap, &change, until, at);
        let mut audit = match &change {
            Change::Collection { new, .. } => Audit::new(acc, "rename", "collections", new),
            Change::Field {
                collection, new, ..
            } => Audit::new(acc, "rename", "fields", format!("{collection}.{new}")),
        };
        let (old, new) = change.keys();
        audit.before = Some(serde_json::json!({ "key": old }));
        audit.after = Some(serde_json::json!({ "key": new }));
        let impact = rename::impact(&a.snap, &change);
        let schema = self.schema.clone();
        save_permissions(&self.ctx, async move {
            schema.rename(&change, &after, until, audit).await?;
            Ok(impact)
        })
        .await
    }
}

#[cfg(test)]
#[path = "rename_tests.rs"]
mod tests;
