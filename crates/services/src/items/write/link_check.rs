//! The one check of the keys a request puts into link columns (issue #1445; OWASP ASVS 5.0.0 V8.2.2): a write links only to an item the
//! caller may read, and a key that is hidden is refused in the words of one that does not exist. Every write that names a link runs as a
//! batch, so a plain write, a nested item, a published draft and a scheduled change all pass here.
//!
//! The keys are read as the caller before the batch runs, in one query for each linked collection. A key that was not found is judged when
//! its write runs, on the stored item under its lock: it may be the link the item has already. A key that the request did not send (a preset, a
//! default, the owner of a nested item) is not the caller's choice, so it is not looked at; a rule or a formula never gives a link its value.
//! A field that points at the users is no relation: people are linked by their ID.

use super::super::ItemService;
use super::graph::Batch;
use headla_core::error::no_item_to_link;
use headla_core::*;
use serde_json::{Map, Value};
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// A key that a request puts into a link column.
#[derive(Debug, Clone)]
struct Wanted {
    field: Field,
    /// The collection the field links to.
    target: String,
    key: Key,
}

impl Wanted {
    /// Is this the link that `stored` has already?
    fn is_held_by(&self, stored: Option<&Item>) -> bool {
        let held = stored.and_then(|item| item.get(&self.field.field));
        held.and_then(|v| key_in(&self.field, v)) == Some(self.key)
    }
}

/// The key that `value`, written to the link `f`, names: itself, or that of the item it changes. None for an item to make, for no link, and
/// for a value that is no key, which the value check refuses. It is read as the column takes it (`7.0` and `" 7 "` are the key 7), so no
/// form of a key passes unseen.
pub(super) fn key_in(f: &Field, value: &Value) -> Option<Key> {
    let kind = f.related_key.unwrap_or_default();
    let written = kind.spec().link_value(value.get("id").unwrap_or(value))?;
    kind.key_of(&written)
}

/// The keys that `sent`, a write of an item of `c`, puts into link columns.
fn wanted(c: &Collection, sent: &Map<String, Value>) -> Vec<Wanted> {
    let links = c.fields.iter().filter(|f| f.has_column());
    links
        .filter_map(|f| {
            Some(Wanted {
                target: f.related_collection.clone()?,
                key: key_in(f, sent.get(&f.field)?)?,
                field: f.clone(),
            })
        })
        .collect()
}

/// Does `sent` put a key into a link column of `c`?
pub(super) fn names_a_link(c: &Collection, sent: &Map<String, Value>) -> bool {
    !wanted(c, sent).is_empty()
}

/// The links one write of a batch asks for.
pub(super) struct Asked {
    /// The index of the write.
    at: usize,
    links: Vec<Wanted>,
}

impl Asked {
    /// The links that `sent` asks for in the write `at` of an item of `c`. The link `back` to the owner of a nested item is Headla's to fill
    /// in, whatever was sent for it.
    pub(super) fn of(
        at: usize,
        c: &Collection,
        sent: &Map<String, Value>,
        back: Option<&Field>,
    ) -> Asked {
        let mut links = wanted(c, sent);
        links.retain(|l| back.is_none_or(|b| b.field != l.field.field));
        Asked { at, links }
    }

    /// Have the write `w` refused when it runs, at the first of these links that the stored item does not have already.
    fn guard(self, w: &mut Write) {
        let inner = w.recalc.take();
        let sent = inner.as_ref().map(|r| r.sent().clone());
        let row = move |stored: Option<&Item>, held: &Row| {
            if let Some(l) = self.links.iter().find(|l| !l.is_held_by(stored)) {
                let why = no_item_to_link(l.key, &l.target);
                return Err(ApiError::UnknownReference(FieldError::new(
                    &l.field.field,
                    why,
                )));
            }
            match &inner {
                Some(recalc) => recalc.row(stored, held),
                None => Ok(held.clone()),
            }
        };
        w.recalc = Some(Recalc::new(sent.unwrap_or_default(), row));
    }
}

impl ItemService {
    /// Check the links the batch asks for: a write with a key the caller may not read, or that is not there, is refused when it runs.
    pub(super) async fn check_links(&self, b: &mut Batch) -> ApiResult<()> {
        let asked = std::mem::take(&mut b.links);
        let mut keys: BTreeMap<&str, BTreeSet<Key>> = BTreeMap::new();
        for l in asked.iter().flat_map(|a| &a.links) {
            keys.entry(&l.target).or_default().insert(l.key);
        }
        let mut seen: BTreeMap<String, HashSet<Key>> = BTreeMap::new();
        for (target, keys) in keys {
            let keys: Vec<Key> = keys.into_iter().collect();
            if b.access.can(&b.caller, target, privileges::SELECT) {
                seen.insert(target.to_string(), self.seen(b, target, &keys).await?);
            }
        }
        for mut a in asked {
            // An item that this write or one before it makes is the caller's own.
            let makes = |l: &Wanted| b.makes(a.at + 1, &l.target, l.key);
            let known = |l: &Wanted| seen.get(&l.target).is_some_and(|s| s.contains(&l.key));
            a.links.retain(|l| !known(l) && !makes(l));
            if a.links.is_empty() {
                continue;
            }
            if let Some(w) = b.writes.get_mut(a.at) {
                a.guard(w);
            }
        }
        Ok(())
    }
}

#[cfg(test)]
#[path = "link_check_tests.rs"]
mod tests;
