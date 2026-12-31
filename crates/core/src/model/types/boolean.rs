//! The `boolean` field type: true or false.

use crate::error::ApiResult;
use crate::items::value::coerce_boolean;
use crate::model::types::{FieldType, TypeSpec};
use crate::model::Field;
use serde_json::Value;

/// The stored type.
pub const TYPE: FieldType = FieldType::Boolean;

crate::registry_entry! {
    Boolean: "boolean", order 50
}

impl TypeSpec for Boolean {
    fn field_type(&self) -> FieldType {
        TYPE
    }

    fn filter_class(&self) -> crate::model::types::FilterClass {
        crate::model::types::FilterClass::Bool
    }

    fn api_name(&self) -> &'static str {
        "boolean"
    }

    fn coerce(&self, coll: &str, f: &Field, v: Value) -> ApiResult<Value> {
        coerce_boolean(coll, f, &v)
    }
}
