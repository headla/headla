//! ActivityService: the log of changes, for those allowed to read it.

use crate::shared::context::Context;
use crate::shared::crud::CrudService;
use headla_access::{allowed_columns, Access};
use headla_core::model::system::{collection_stays, is_system};
use headla_core::*;
use headla_db::{ActivityRepository, Repositories};
use serde_json::Value;
use std::sync::Arc;

pub mod export;

pub struct ActivityService {
    ctx: Arc<Context>,
    activity: Arc<dyn ActivityRepository>,
}

crate::opaque_debug!(ActivityService);

impl CrudService for ActivityService {
    fn ctx(&self) -> &Context {
        &self.ctx
    }
}

/// The activity service, wired to its repository.
pub(crate) fn build(ctx: &Arc<Context>, repos: &Repositories) -> ActivityService {
    ActivityService::new(ctx.clone(), repos.activity.clone())
}

impl ActivityService {
    pub fn new(ctx: Arc<Context>, activity: Arc<dyn ActivityRepository>) -> ActivityService {
        ActivityService { ctx, activity }
    }

    /// The entries `q` asks for (needs `headla:activity` select). The sort
    /// keys and days are checked first, so a bad one is a 400, not a database
    /// error. Changed values are cut down to what the caller may read.
    pub async fn list(&self, q: &ActivityQuery, acc: &Caller) -> ApiResult<Vec<Activity>> {
        let a = self.require(acc, "headla:activity", "select").await?;
        parse_sort(&q.sort, &ACTIVITY_SORT)?;
        for day in [&q.from, &q.to].into_iter().flatten() {
            if !valid_day(day) {
                return Err(ApiError::invalid_query(
                    "Days are written as YYYY-MM-DD, for example 2026-11-25.",
                ));
            }
        }
        let mut q = q.clone();
        // A zone is read by its one name, and one that names no zone is refused before the database sees it (issue #109).
        if let Some(zone) = &q.zone {
            let known = headla_core::time::zones::canonical(zone).ok_or_else(|| {
                ApiError::invalid_query(
                    "A time zone is written by its name, for example Europe/Berlin.",
                )
            })?;
            q.zone = Some(known.to_string());
        }
        q.role_scope = RoleScope {
            members: sees(&a, acc, "users", "roles"),
            row_policies: sees(&a, acc, "row_policies", "role_id"),
        };
        let list = self.activity.list(&q).await?;
        Ok(list.into_iter().map(|e| redact(e, &a, acc)).collect())
    }

    /// The history of one item, newest first.
    pub async fn history(
        &self,
        coll: &str,
        id: &str,
        limit: i64,
        acc: &Caller,
    ) -> ApiResult<Vec<Activity>> {
        let q = ActivityQuery {
            limit,
            item: Some((coll.into(), id.into())),
            ..Default::default()
        };
        self.list(&q, acc).await
    }
}

/// Keep only the listed fields of a JSON object.
fn keep(v: Value, fields: &[String]) -> Value {
    match v {
        Value::Object(o) => {
            Value::Object(o.into_iter().filter(|(k, _)| fields.contains(k)).collect())
        }
        other => other,
    }
}

/// May the caller read the changed values of `coll` in the log (all of them: a read grant they hold, of an own role, of a role it is
/// based on (issue #1128), of an access policy attached to one of these (issue #1327) or of the public role, that no row policy limits)?
/// Never those of an entry about one of Headla's own things, also in a project that has a collection of that name from before it was
/// reserved (issue #1411).
fn reads_values(a: &Access, acc: &Caller, coll: &str) -> bool {
    let limited = |role: &str| {
        a.row_policies
            .iter()
            .any(|p| p.collection == coll && p.privilege == "select" && p.role_id == role)
    };
    let whole = a.grants.iter().any(|g| {
        g.collection == coll
            && g.privilege == "select"
            && g.effect == "allow"
            && acc.holds_grants_of(&g.role_id, &g.privilege)
            && !limited(&g.role_id)
    });
    // `files` is the one system collection with items and grants of its own.
    let has_items = !is_system(coll) || collection_stays(coll);
    has_items && a.collection(coll).is_some() && a.can(acc, coll, "select") && whole
}

/// Does the caller see `field` in the logged values of `coll`, the way `redact` cuts them? A filter on that field would
/// otherwise tell what the log hides (review of issue #423).
fn sees(a: &Access, acc: &Caller, coll: &str, field: &str) -> bool {
    acc.superuser
        || (reads_values(a, acc, coll)
            && allowed_columns(a, acc, coll, "select").is_none_or(|c| c.iter().any(|f| f == field)))
}

/// The entry with its before and after values cut down to what the caller may
/// read: nothing without `select` on the collection, nothing when row policies
/// limit which rows the caller sees (the log has no row to test), and only
/// the granted columns otherwise. Superusers see everything.
fn redact(mut e: Activity, a: &Access, acc: &Caller) -> Activity {
    if acc.superuser || (e.before.is_none() && e.after.is_none()) {
        return e;
    }
    if !reads_values(a, acc, &e.collection) {
        e.before = None;
        e.after = None;
        return e;
    }
    if let Some(cols) = allowed_columns(a, acc, &e.collection, "select") {
        e.before = e.before.map(|v| keep(v, &cols));
        e.after = e.after.map(|v| keep(v, &cols));
    }
    e
}

#[cfg(test)]
#[path = "activity_tests.rs"]
mod tests;
