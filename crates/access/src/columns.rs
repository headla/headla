//! Column grants: which columns a caller may read or write.

use crate::enforcer::Access;
use crate::related;
use headla_core::items::unknown;
use headla_core::*;
use serde_json::{Map, Value};

/// Columns the caller may use for `privilege` on `coll`: None = all.
/// Union over the allow grants the caller holds (its roles', those of the roles these are based on, issue #1128, and the public role's read grants,
/// issues #576 and #744); any grant without a column list allows all.
pub fn allowed_columns(
    snap: &Snapshot,
    caller: &Caller,
    coll: &str,
    privilege: &str,
) -> Option<Vec<String>> {
    if caller.superuser {
        return None;
    }
    let mut cols: Vec<String> = vec![];
    for g in snap.grants.iter().filter(|g| {
        g.collection == coll
            && g.privilege == privilege
            && g.effect == "allow"
            && caller.holds_grants_of(&g.role_id, privilege)
    }) {
        cols.extend(g.columns.as_ref()?.iter().cloned());
    }
    cols.push("id".into());
    cols.sort();
    cols.dedup();
    Some(cols)
}

/// May the caller use `privilege` on `coll`, and does a grant cover the column `field`?
pub(crate) fn covers(
    access: &Access,
    caller: &Caller,
    (coll, privilege): (&str, &str),
    field: &str,
) -> bool {
    let columns = || allowed_columns(access, caller, coll, privilege);
    access.can(caller, coll, privilege)
        && columns().is_none_or(|cols| cols.iter().any(|c| c == field))
}

/// The collection as this caller may use it with `privilege`: only granted columns.
pub fn visible(snap: &Snapshot, c: &Collection, caller: &Caller, privilege: &str) -> Collection {
    match allowed_columns(snap, caller, &c.collection, privilege) {
        None => c.clone(),
        Some(cols) => Collection {
            fields: c
                .fields
                .iter()
                .filter(|f| cols.contains(&f.field))
                .cloned()
                .collect(),
            ..c.clone()
        },
    }
}

/// 403 for a column the caller's grants don't cover.
pub fn column_forbidden(field: &str, coll: &str) -> ApiError {
    ApiError::ForbiddenBecause(format!(
        "You don't have permission to use field \"{field}\" in \"{coll}\"."
    ))
}

/// The query may only filter, sort or aggregate on columns the caller may read, of the collection `c` and of every collection its relations
/// lead to (`related`). A column that is hidden from the caller is refused as one that does not exist (issue #1377): the same check gives
/// both answers, in the order the query names the columns, so nothing beside the log tells them apart.
pub fn check_read_columns(
    access: &Access,
    caller: &Caller,
    c: &Collection,
    q: &Query,
) -> ApiResult<()> {
    let coll = c.collection.as_str();
    if let Some(f) = &q.filter {
        related::filter(access, caller, coll, f, 0)?;
    }
    for s in &q.sort {
        let key = s.strip_prefix('-').unwrap_or(s);
        related::path(access, caller, coll, key, unknown::sort_field)?;
    }
    for (_, f) in q.aggregate.iter().filter(|(_, f)| f != "*") {
        related::path(access, caller, coll, f, unknown::aggregate_field)?;
    }
    Ok(())
}

/// Reject payload fields the collection does not have and those the caller's column grants don't cover (automatic fields are ignored).
/// The caller is told that a field is refused only when they may read it; to anyone else it does not exist (issue #1377). Only
/// [`crate::checked_write`] calls it, so a write that is checked also gets its presets (issue #1172).
pub(crate) fn check_write_columns(
    access: &Access,
    c: &Collection,
    caller: &Caller,
    privilege: &str,
    obj: &Map<String, Value>,
) -> ApiResult<()> {
    let coll = c.collection.as_str();
    let writable = allowed_columns(access, caller, coll, privilege);
    for key in obj.keys() {
        let missing = ApiError::invalid_payload(unknown::written_field(key, coll));
        let Some(field) = c.field(key) else {
            return Err(missing);
        };
        if writable.as_ref().is_none_or(|cols| cols.contains(key)) {
            continue;
        }
        if !covers(access, caller, (coll, privileges::SELECT), key) {
            return ApiError::unseen(missing, column_forbidden(key, coll).to_string());
        }
        if !field.is_auto() {
            return Err(column_forbidden(key, coll));
        }
    }
    Ok(())
}

#[cfg(test)]
#[path = "columns_tests.rs"]
mod tests;
