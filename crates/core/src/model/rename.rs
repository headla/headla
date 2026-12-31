//! Renaming a key (issue #2): the key of a collection (its table) or of a field (its column) is a schema change, and everything that
//! names it follows: the relations and what they point at, the grants and the columns they list, the row policies and the field keys in
//! their conditions, the title field and the old keys that still work. This file is the pure part: what a name may be, what the
//! data model looks like after the change (the one place that says what follows), what the change touches (shown before it is made),
//! and which row policies it rewrites. The database does the same in one transaction (`headla-db`), and a test holds the two together.

use super::index::index_name;
use super::names::{check_collection_key, held_by_alias};
use super::recipes::m2m::check_link_order_stays;
use super::system::{check_collection_may_go, check_field_may_go};
use super::{valid_identifier, AliasKind, Collection, KeyAlias, Snapshot};
use crate::error::{ApiError, ApiResult};
use serde_json::Value;

/// The most days an old key may keep working.
pub const MOST_ALIAS_DAYS: u32 = 365;

/// What is renamed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Collection {
        old: String,
        new: String,
    },
    Field {
        collection: String,
        old: String,
        new: String,
    },
}

impl Change {
    /// The key it has now and the key it gets.
    pub fn keys(&self) -> (&str, &str) {
        match self {
            Change::Collection { old, new } | Change::Field { old, new, .. } => (old, new),
        }
    }
}

mod filter;
mod impact;

pub use filter::rename_in_filter;
pub use impact::{impact, policies_changed, Impact};

/// Is the change allowed? A name that is not a name, is taken (by a collection, a field, or an old key that still works) or is the
/// same as now is refused with what is wrong.
pub fn check(snap: &Snapshot, change: &Change, now: i64) -> ApiResult<()> {
    match change {
        Change::Collection { old, new } => check_collection(snap, (old, new), now),
        Change::Field {
            collection,
            old,
            new,
        } => check_field(snap, collection, (old, new), now),
    }
}

fn check_collection(snap: &Snapshot, (old, new): (&str, &str), now: i64) -> ApiResult<()> {
    if snap.collection(old).is_none() {
        return Err(ApiError::forbidden());
    }
    if old == new {
        return Err(ApiError::invalid_payload("The new key is the one it has."));
    }
    check_collection_may_go(old, "renamed")?;
    check_collection_key(snap, new)?;
    // The old key of this very collection may be taken again: that is renaming it back.
    match snap.collection_alias(new, now).filter(|a| a.new_key != old) {
        Some(a) => Err(held_by_alias(new, a)),
        None => Ok(()),
    }
}

fn check_field(
    snap: &Snapshot,
    collection: &str,
    (old, new): (&str, &str),
    now: i64,
) -> ApiResult<()> {
    let c = snap
        .collection(collection)
        .ok_or_else(ApiError::forbidden)?;
    let f = c.field(old).ok_or_else(ApiError::forbidden)?;
    if f.is_pk() {
        return Err(ApiError::invalid_payload(
            "The key of the primary key can not be renamed.",
        ));
    }
    if old == new {
        return Err(ApiError::invalid_payload("The new key is the one it has."));
    }
    check_field_may_go(collection, old, "renamed")?;
    check_link_order_stays(c, f)?;
    if !valid_identifier(new) {
        return Err(ApiError::field(
            "to",
            "Keys use lowercase letters, digits and underscores, and start with a letter.",
        ));
    }
    if c.field(new).is_some() {
        return Err(ApiError::not_unique(format!(
            "Field \"{new}\" already exists in \"{collection}\"."
        )));
    }
    if let Some(reader) = crate::items::rules::reader_of(c, old) {
        return Err(ApiError::invalid_payload(format!(
            "The formula or a rule of \"{reader}\" reads \"{old}\". Change it first, then rename the field."
        )));
    }
    match snap
        .field_alias(collection, new, now)
        .filter(|a| a.new_key != old)
    {
        Some(a) => Err(held_by_alias(new, a)),
        None => Ok(()),
    }
}

/// The key of a field after a rename of `(collection, old)` to `new`, for a reference `at` to a field of `in_collection`.
fn follow(
    key: &Option<String>,
    in_collection: &str,
    (coll, old, new): (&str, &str, &str),
) -> Option<String> {
    key.as_ref().map(|k| {
        if in_collection == coll && k == old {
            new.to_string()
        } else {
            k.clone()
        }
    })
}

/// The data model after the change, with the alias that keeps the old key working until `alias_until` when one is asked for (made at `now`).
pub fn apply(snap: &Snapshot, change: &Change, alias_until: Option<i64>, now: i64) -> Snapshot {
    let mut after = snap.clone();
    match change {
        Change::Collection { old, new } => collection(&mut after, old, new),
        Change::Field {
            collection,
            old,
            new,
        } => field(&mut after, snap, (collection, old, new)),
    }
    // Taking back the old key ends the alias that stood for it.
    let (kind, owner) = match change {
        Change::Collection { .. } => (AliasKind::Collection, ""),
        Change::Field { collection, .. } => (AliasKind::Field, collection.as_str()),
    };
    let back = change.keys().1;
    after.aliases.retain(|a| {
        !(a.kind == kind
            && a.old_key == back
            && (kind == AliasKind::Collection || a.collection == owner))
    });
    if let Some(expires) = alias_until {
        let (kind, collection, (old, new)) = match change {
            Change::Collection { old, new } => (AliasKind::Collection, String::new(), (old, new)),
            Change::Field {
                collection,
                old,
                new,
            } => (AliasKind::Field, collection.clone(), (old, new)),
        };
        after.aliases.push(KeyAlias {
            kind,
            collection,
            old_key: old.clone(),
            new_key: new.clone(),
            expires,
            created: now,
        });
    }
    after
}

/// The indexes of `c` get the names an index on their fields has, so the old key gives nothing away when it is used again (issue #1857).
fn name_indexes(c: &mut Collection) {
    for i in &mut c.indexes {
        i.name = index_name(&c.collection, &i.fields);
    }
}

fn collection(s: &mut Snapshot, old: &str, new: &str) {
    let swap = |x: &mut String| {
        if x == old {
            *x = new.to_string();
        }
    };
    for c in &mut s.collections {
        swap(&mut c.collection);
        for f in &mut c.fields {
            f.related_collection.iter_mut().for_each(swap);
            f.junction_collection.iter_mut().for_each(swap);
        }
        if c.collection == new {
            name_indexes(c);
        }
    }
    s.grants.iter_mut().for_each(|g| swap(&mut g.collection));
    s.row_policies
        .iter_mut()
        .for_each(|p| swap(&mut p.collection));
    for a in &mut s.aliases {
        match a.kind {
            AliasKind::Collection => swap(&mut a.new_key),
            AliasKind::Field => swap(&mut a.collection),
        }
    }
}

fn field(s: &mut Snapshot, before: &Snapshot, (coll, old, new): (&str, &str, &str)) {
    let target = (coll, old, new);
    for c in &mut s.collections {
        let here = c.collection.clone();
        if here == coll {
            c.title_field = follow(&c.title_field, &here, target);
            // An index on several fields names the fields it covers.
            for k in c.indexes.iter_mut().flat_map(|i| i.fields.iter_mut()) {
                if k == old {
                    *k = new.to_string();
                }
            }
            name_indexes(c);
        }
        for f in &mut c.fields {
            if here == coll && f.field == old {
                f.field = new.to_string();
            }
            // A one-to-many or one-to-one reads the field of the related collection; a many-to-many the fields of its junction.
            let through = f
                .junction_collection
                .as_deref()
                .or(f.related_collection.as_deref())
                .unwrap_or("");
            f.related_field = follow(&f.related_field, through, target);
            let junction = f.junction_collection.clone().unwrap_or_default();
            f.junction_field = follow(&f.junction_field, &junction, target);
        }
    }
    for g in s.grants.iter_mut().filter(|g| g.collection == coll) {
        g.columns.iter_mut().flatten().for_each(|k| {
            if k == old {
                *k = new.to_string();
            }
        });
        if let Some(presets) = &mut g.presets {
            if let Some(value) = presets.remove(old) {
                presets.insert(new.to_string(), value);
            }
        }
    }
    for p in &mut s.row_policies {
        let rewrite = |e: &Option<Value>| {
            e.as_ref()
                .map(|v| rename_in_filter(before, &p.collection, v, target))
        };
        (p.using_expr, p.check_expr) = (rewrite(&p.using_expr), rewrite(&p.check_expr));
    }
    for a in s
        .aliases
        .iter_mut()
        .filter(|a| a.kind == AliasKind::Field && a.collection == coll && a.new_key == old)
    {
        a.new_key = new.to_string();
    }
}

#[cfg(test)]
mod check_tests;
#[cfg(test)]
mod fixture_tests;
#[cfg(test)]
mod impact_tests;
#[cfg(test)]
mod junction_tests;
