//! The key a write of a batch refers to: one that is there, or one that an earlier write of the same batch makes. The value checks, the
//! formulas and the rules of a write read the key itself when it is there, and a stand-in of its kind until it is made.

use super::Key;
use crate::model::Field;
use crate::{ApiError, ApiResult};
use serde_json::Value;

/// The key of an item: known, or that of the write with this index in the batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum KeyRef {
    Known(Key),
    Made(usize),
}

impl KeyRef {
    /// The key when it is there; None for one that a write of the batch makes.
    pub fn known(self) -> Option<Key> {
        match self {
            KeyRef::Known(key) => Some(key),
            KeyRef::Made(_) => None,
        }
    }

    /// The key itself, once the writes before it have run and made the keys `made`.
    pub fn key(self, made: &[Key]) -> ApiResult<Key> {
        let missing = || ApiError::internal("a write refers to one that has not run");
        match self {
            KeyRef::Known(key) => Ok(key),
            KeyRef::Made(at) => made.get(at).copied().ok_or_else(missing),
        }
    }

    /// The value a payload holds for this key in the link `f`: the key itself, or a stand-in of the link's key kind until an earlier
    /// write makes it, so the value checks of the owner pass (a number for a number collection, the nil UUID for a UUID collection, a
    /// text key for a text collection).
    pub fn value_in(self, f: &Field) -> Value {
        match self {
            KeyRef::Known(key) => key.to_value(),
            KeyRef::Made(_) => f.related_key.unwrap_or_default().spec().stand_in(),
        }
    }
}

// Closest test: `a_nested_item_is_checked_with_a_stand_in_of_its_back_link_kind` in `headla-services` (`items/write/held.rs`), which
// reads the payload of a nested item. It cannot be extended: it plans a payload and runs no write.
#[cfg(test)]
#[test]
fn a_key_is_the_one_that_is_there_or_the_one_its_write_made() {
    let made = [Key::Number(7), Key::Number(8)];
    assert_eq!(KeyRef::Known(Key::Number(3)).key(&made), Ok(Key::Number(3)));
    assert_eq!(KeyRef::Made(1).key(&made), Ok(Key::Number(8)));
    assert!(KeyRef::Made(2).key(&made).is_err());
    let known = [KeyRef::Known(Key::Number(3)), KeyRef::Made(1)].map(KeyRef::known);
    assert_eq!(known, [Some(Key::Number(3)), None]);
    // In a payload, the key that is there is itself and one to come is a stand-in the value check takes.
    let link = Field::new("post", crate::model::FieldType::M2o);
    assert_eq!(KeyRef::Known(Key::Number(3)).value_in(&link), 3);
    assert_eq!(KeyRef::Made(1).value_in(&link), 0);
}
