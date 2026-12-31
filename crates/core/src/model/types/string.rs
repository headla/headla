//! The `string` field type: short text (also written `csv` or `hash`).

use crate::error::ApiResult;
use crate::items::value::text;
use crate::model::types::{FieldType, TypeSpec};
use crate::model::Field;
use serde_json::Value;

/// The stored type.
pub const TYPE: FieldType = FieldType::String;

crate::registry_entry! {
    String: "string", order 10
}

impl TypeSpec for String {
    fn field_type(&self) -> FieldType {
        TYPE
    }

    fn api_name(&self) -> &'static str {
        "string"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["csv", "hash"]
    }

    fn coerce(&self, coll: &str, f: &Field, v: Value) -> ApiResult<Value> {
        text(coll, f, v, false)
    }

    fn shown_as_text(&self) -> bool {
        true
    }
}
