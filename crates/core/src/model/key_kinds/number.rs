//! The `number` kind of key: a whole number, counted up by the database (`bigserial`).

use crate::error::{reason, ApiError, ApiResult};
use crate::items::Key;
use crate::model::key_kinds::{KeyKind, KeyKindSpec};
use crate::model::FieldType;
use serde_json::{json, Value};

crate::registry_entry! {
    /// Whole-number keys.
    Number: "number", order 0
}

/// The largest number key an administrator may give to a new item: the largest whole number that every JSON client holds exactly (2^53 - 1),
/// less a million, so that the items after it have keys of that kind too.
pub const MOST_GIVEN: i64 = 9_007_199_253_740_991;

/// The kind of number keys.
pub fn kind() -> KeyKind {
    KeyKind::new(&ENTRY)
}

impl KeyKindSpec for Number {
    fn described(&self) -> &'static str {
        "a whole number"
    }

    fn holds(&self, key: Key) -> bool {
        key.number().is_some()
    }

    fn read(&self, v: &Value) -> Option<Key> {
        v.as_i64().map(Key::Number)
    }

    fn link_value(&self, v: &Value) -> Option<Value> {
        crate::items::value::whole_number(v).map(|n| json!(n))
    }

    fn field_type(&self) -> FieldType {
        crate::model::types::integer::TYPE
    }

    fn stand_in(&self) -> Value {
        json!(0)
    }

    /// A key that is given moves the counter of the collection for everybody, so only an administrator gives one, and never one so large
    /// that the counter comes to its end.
    fn may_be_given(&self, key: Key, administrator: bool) -> ApiResult<()> {
        if !administrator {
            return Err(ApiError::field_because(
                "id",
                "Headla numbers the items of this collection, and only an administrator may choose the number of a new one. Leave \"id\" out.",
                reason::ADMINISTRATOR_ONLY,
            ));
        }
        match key.number() {
            Some(1..=MOST_GIVEN) => Ok(()),
            _ => Err(ApiError::field(
                "id",
                format!("\"id\" must be a whole number from 1 to {MOST_GIVEN}."),
            )),
        }
    }

    fn counter(&self) -> bool {
        true
    }
}
