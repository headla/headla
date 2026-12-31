//! The `text` field type: long text.

use crate::error::ApiResult;
use crate::items::value::text;
use crate::model::types::{FieldType, TypeSpec};
use crate::model::Field;
use serde_json::Value;

/// The stored type.
pub const TYPE: FieldType = FieldType::Text;

crate::registry_entry! {
    Text: "text", order 20
}

impl TypeSpec for Text {
    fn field_type(&self) -> FieldType {
        TYPE
    }

    fn api_name(&self) -> &'static str {
        "text"
    }

    fn coerce(&self, coll: &str, f: &Field, v: Value) -> ApiResult<Value> {
        text(coll, f, v, false)
    }

    fn indexable(&self) -> bool {
        false
    }

    fn shown_as_text(&self) -> bool {
        true
    }

    fn by_words(&self) -> bool {
        true
    }
}
