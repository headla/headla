//! The `integer` field type: whole numbers (also written `bigInteger`).

use crate::error::ApiResult;
use crate::items::value::coerce_whole_number;
use crate::model::types::{FieldType, TypeSpec};
use crate::model::Field;
use serde_json::Value;

/// The stored type.
pub const TYPE: FieldType = FieldType::Integer;

crate::registry_entry! {
    Integer: "integer", order 30
}

impl TypeSpec for Integer {
    fn field_type(&self) -> FieldType {
        TYPE
    }

    fn filter_class(&self) -> crate::model::types::FilterClass {
        crate::model::types::FilterClass::Number
    }

    fn api_name(&self) -> &'static str {
        "integer"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["bigInteger"]
    }

    fn relation(&self) -> Option<FieldType> {
        Some(FieldType::M2o)
    }

    fn coerce(&self, coll: &str, f: &Field, v: Value) -> ApiResult<Value> {
        coerce_whole_number(coll, f, &v)
    }
}
