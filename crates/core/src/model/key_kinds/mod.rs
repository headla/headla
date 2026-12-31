//! Kinds of key (issue #976): what the key column of a collection holds. One module per kind in this folder (`number`, `uuid`, `text`),
//! each with `pub static ENTRY` of a type that implements [`KeyKindSpec`]: how a key of the kind is read and described, the
//! field type of the key, and the value that stands in for a key not yet known. The SQL of each kind is the module of the same
//! name in `headla-db` (`query/key_kinds`). The list is generated from the folder (`headla-registry-build`), so a new kind is a
//! new file. An ID type names the kind of key it holds (`IdTypeSpec::key_kind`); a [`KeyKind`] is a handle to an entry, stored
//! and sent as its id.

use crate::error::ApiResult;
use crate::items::Key;
use crate::model::FieldType;
use crate::registry::{Entry, Registry};
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use serde_json::Value;
use std::fmt;
use std::sync::OnceLock;

/// What a kind of key is.
pub trait KeyKindSpec: Entry {
    /// What a key of this kind is, for a message: "must be …" (`a whole number`, `a UUID`).
    fn described(&self) -> &'static str;

    /// Is `key` of this kind?
    fn holds(&self, key: Key) -> bool;

    /// The key a JSON value names, read strictly: the form the API writes keys of this kind in (the explicit `id` of a new item).
    /// A key written as text (a UUID, a text key) by default; a kind written otherwise reads its own form.
    fn read(&self, v: &Value) -> Option<Key> {
        v.as_str().and_then(Key::read).filter(|k| self.holds(*k))
    }

    /// The value a link to a collection of this kind stores for `v`, read leniently (a text of digits is a number); None when `v`
    /// is no key of this kind.
    fn link_value(&self, v: &Value) -> Option<Value>;

    /// The field type of the `id` field of a collection with keys of this kind.
    fn field_type(&self) -> FieldType;

    /// A value of this kind that stands in for a key not yet known (a link whose target is made in the same write).
    fn stand_in(&self) -> Value;

    /// May the person who makes an item give it `key`, a key of this kind? The refusal names the field `id`. Any key by default; a kind whose
    /// keys the database counts is not free to choose (issue #1851).
    fn may_be_given(&self, _key: Key, _administrator: bool) -> ApiResult<()> {
        Ok(())
    }

    /// Does the database count the keys up, so they sort in the order the items were made?
    fn counter(&self) -> bool {
        false
    }
}

include!(concat!(env!("OUT_DIR"), "/key_kinds.rs"));

/// The built-in kinds of key, as one shared registry.
pub fn shared() -> &'static Registry<dyn KeyKindSpec> {
    static SHARED: OnceLock<Registry<dyn KeyKindSpec>> = OnceLock::new();
    SHARED.get_or_init(|| Registry::new(entries()))
}

/// The kind of key a collection holds: a handle to its entry. Two handles are equal when their ids are; it is stored and sent as
/// the id (`"number"`, `"uuid"`). The default is a number, the kind every collection had before ID types.
#[derive(Clone, Copy)]
pub struct KeyKind(&'static dyn KeyKindSpec);

impl KeyKind {
    /// The handle of `spec`.
    pub const fn new(spec: &'static dyn KeyKindSpec) -> KeyKind {
        KeyKind(spec)
    }

    /// The kind with this id, when one is registered.
    pub fn named(id: &str) -> Option<KeyKind> {
        shared().get(id).map(KeyKind)
    }

    /// The entry of the kind.
    pub fn spec(self) -> &'static dyn KeyKindSpec {
        self.0
    }

    /// The id of the kind.
    pub fn id(self) -> &'static str {
        self.0.id()
    }

    /// What a key of this kind is, for a message: "must be …".
    pub fn described(self) -> &'static str {
        self.0.described()
    }

    /// The key a JSON value names, when it is a key of this kind (a stored link, a value sent by the admin); a text of digits is
    /// a number, as [`Key::read_value`] reads it.
    pub fn key_of(self, v: &Value) -> Option<Key> {
        Key::read_value(v).filter(|k| k.is_of(self))
    }

    /// The key a text names (an address, a form), when it is a key of this kind (issue #977).
    pub fn parse(self, text: &str) -> Option<Key> {
        Key::read(text).filter(|k| k.is_of(self))
    }

    /// The kind of `key`: the first registered kind that holds it.
    pub fn of_key(key: Key) -> KeyKind {
        shared()
            .all()
            .iter()
            .copied()
            .find(|k| k.holds(key))
            .map_or_else(KeyKind::default, KeyKind)
    }
}

impl Default for KeyKind {
    fn default() -> KeyKind {
        KeyKind(&number::ENTRY)
    }
}

impl PartialEq for KeyKind {
    fn eq(&self, other: &KeyKind) -> bool {
        self.id() == other.id()
    }
}

impl Eq for KeyKind {}

impl fmt::Debug for KeyKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "KeyKind({})", self.id())
    }
}

impl Serialize for KeyKind {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.id())
    }
}

impl<'de> Deserialize<'de> for KeyKind {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<KeyKind, D::Error> {
        let id = String::deserialize(d)?;
        KeyKind::named(&id).ok_or_else(|| {
            serde::de::Error::custom(format!(
                "{id:?} is not a kind of key",
                id = crate::items::told(&id)
            ))
        })
    }
}

#[cfg(test)]
mod key_kinds_tests;
