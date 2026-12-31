//! The `uuid` kind of key: a UUID made by Headla (`IdTypeSpec::new_key`), written by the API as lower-case text.

use crate::items::Key;
use crate::model::key_kinds::{KeyKind, KeyKindSpec};
use crate::model::FieldType;
use serde_json::{json, Value};

crate::registry_entry! {
    /// UUID keys.
    Uuid: "uuid", order 10
}

/// The kind of UUID keys.
pub fn kind() -> KeyKind {
    KeyKind::new(&ENTRY)
}

impl KeyKindSpec for Uuid {
    fn described(&self) -> &'static str {
        "a UUID"
    }

    fn holds(&self, key: Key) -> bool {
        key.uuid().is_some()
    }

    fn link_value(&self, v: &Value) -> Option<Value> {
        Key::read_value(v)
            .and_then(Key::uuid)
            .map(|u| json!(u.to_string()))
    }

    fn field_type(&self) -> FieldType {
        crate::model::types::uuid::TYPE
    }

    fn stand_in(&self) -> Value {
        json!(::uuid::Uuid::nil().to_string())
    }
}
