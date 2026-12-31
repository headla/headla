//! The `text` kind of key (issue #509): a short text the person gives when the item is made (a slug, a code), following the
//! rule of `items/text_key.rs`. A text key is never a whole number or a UUID, so its text names its kind.

use crate::items::Key;
use crate::model::key_kinds::{KeyKind, KeyKindSpec};
use crate::model::FieldType;
use serde_json::{json, Value};

crate::registry_entry! {
    /// Text keys given by the person.
    Text: "text", order 20
}

/// The kind of text keys.
pub fn kind() -> KeyKind {
    KeyKind::new(&ENTRY)
}

impl KeyKindSpec for Text {
    // The words of `items/text_key.rs`'s `RULE` (a test holds them together).
    fn described(&self) -> &'static str {
        "a text key (1 to 64 letters, digits, - or _, starting with a letter)"
    }

    fn holds(&self, key: Key) -> bool {
        matches!(key, Key::Text(_))
    }

    fn link_value(&self, v: &Value) -> Option<Value> {
        self.read(v).map(Key::to_value)
    }

    fn field_type(&self) -> FieldType {
        crate::model::types::string::TYPE
    }

    fn stand_in(&self) -> Value {
        json!("stand-in")
    }
}
