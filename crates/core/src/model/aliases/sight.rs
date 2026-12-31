//! What the caller of a request may name (issue #1429): an old key is read as the new one only where the caller may use what the new key
//! names. To anyone else it is a key like any other that does not exist, and it leads nowhere.

use super::walk::note;
use super::{KeyAlias, Snapshot};
use crate::access::privileges::{DELETE, INSERT, SELECT, UPDATE};
use crate::model::relations::{self, Shape};
use serde_json::Value;
use std::cell::RefCell;

/// What a request does with the thing a key names. A write and a request to the model say which privilege they need.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Use {
    /// It reads it: the query of a request for items.
    Read,
    /// It writes it: the keys of the body, for an item that is made (`insert`) or changed (`update`).
    Write(&'static str),
    /// It asks about the model (`select`) or changes it: the routes of the collections and the fields.
    Model(&'static str),
}

/// The privilege a request needs for what its path names. A `POST` makes something in a collection; one to an address below the collection's
/// own (a rename, a restore, a schedule) changes what is there.
pub(super) fn needs(method: &str, path: &[&str]) -> &'static str {
    match method {
        "POST" if path.len() > 3 => UPDATE,
        "POST" => INSERT,
        "PATCH" | "PUT" => UPDATE,
        "DELETE" => DELETE,
        _ => SELECT,
    }
}

/// May the caller make this use of a collection, or of a field of it? Both by their current key.
pub type May<'a> = &'a dyn Fn(Use, &str, Option<&str>) -> bool;

/// The model as the keys of one part of a request are read in it.
#[derive(Clone, Copy)]
pub(super) struct Sight<'a> {
    pub snap: &'a Snapshot,
    pub may: May<'a>,
    /// What this part of the request does with the fields it names.
    pub makes: Use,
    /// The old keys of fields that stayed as they were sent, because the caller may not make that use of the field.
    pub refused: &'a RefCell<Vec<KeyAlias>>,
}

impl Sight<'_> {
    /// The model as the keys of `item` are read in it, which a write holds under a relation key: an item with an `id` is changed, one
    /// without is made, whatever the request does with the item around it.
    pub fn nested(&self, item: &Value) -> Self {
        let changed = item.get("id").is_some_and(|id| !id.is_null());
        let makes = Use::Write(if changed { UPDATE } else { INSERT });
        Self { makes, ..*self }
    }

    /// The alias that makes `old` mean a collection the caller may use.
    pub fn collection_alias(&self, old: &str, now: i64) -> Option<&KeyAlias> {
        let alias = self.snap.collection_alias(old, now);
        alias.filter(|a| (self.may)(self.makes, &a.new_key, None))
    }

    /// The alias that makes `old` mean a field of `collection` the caller may use; one they may not use is noted as refused.
    pub fn field_alias(&self, collection: &str, old: &str, now: i64) -> Option<&KeyAlias> {
        let alias = self.snap.field_alias(collection, old, now)?;
        if (self.may)(self.makes, collection, Some(&alias.new_key)) {
            return Some(alias);
        }
        note(&mut self.refused.borrow_mut(), alias);
        None
    }

    /// The collection a relation field of `collection` points at (both by their current key); None for a field that is not a relation, and
    /// for one the caller may not use: the keys after it stay as they were sent.
    pub fn related(&self, collection: &str, field: &str) -> Option<String> {
        let found = self.snap.collection(collection)?.field(field)?;
        let to = found.related_collection.clone();
        to.filter(|_| (self.may)(self.makes, collection, Some(field)))
    }

    /// Does the relation field of `collection` hold many items? Then a write may give it an object of changes.
    pub fn leads_to_many(&self, collection: &str, field: &str) -> bool {
        let found = self
            .snap
            .collection(collection)
            .and_then(|c| c.field(field));
        let kind = found.and_then(relations::of);
        kind.is_some_and(|k| k.shape() == Shape::Many)
    }
}

#[cfg(test)]
#[path = "sight_tests.rs"]
mod tests;
