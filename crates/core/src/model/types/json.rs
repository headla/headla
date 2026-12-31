//! The `json` field type: any JSON value.

use crate::error::ApiResult;
use crate::model::types::{FieldType, TypeSpec};
use crate::model::Field;
use serde_json::Value;

/// The stored type.
pub const TYPE: FieldType = FieldType::Json;

crate::registry_entry! {
    Json: "json", order 70
}

impl TypeSpec for Json {
    fn field_type(&self) -> FieldType {
        TYPE
    }

    fn api_name(&self) -> &'static str {
        "json"
    }

    fn coerce(&self, _coll: &str, _f: &Field, v: Value) -> ApiResult<Value> {
        Ok(v)
    }

    fn indexable(&self) -> bool {
        false
    }
}
