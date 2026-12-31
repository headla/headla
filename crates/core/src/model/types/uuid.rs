//! The `uuid` field type: a UUID.

use crate::error::ApiResult;
use crate::items::value::text;
use crate::model::types::{FieldType, TypeSpec};
use crate::model::Field;
use serde_json::Value;

/// The stored type.
pub const TYPE: FieldType = FieldType::Uuid;

crate::registry_entry! {
    Uuid: "uuid", order 80
}

impl TypeSpec for Uuid {
    fn field_type(&self) -> FieldType {
        TYPE
    }

    fn api_name(&self) -> &'static str {
        "uuid"
    }

    fn coerce(&self, coll: &str, f: &Field, v: Value) -> ApiResult<Value> {
        text(coll, f, v, true)
    }
}
