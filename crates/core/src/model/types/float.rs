//! The `float` field type: numbers with decimals (also `decimal`), exact: stored as `numeric` and answered as text such as
//! `"19.99"` (issue #253).

use crate::error::ApiResult;
use crate::items::value::coerce_decimal;
use crate::model::types::{FieldType, TypeSpec};
use crate::model::Field;
use serde_json::Value;

/// The stored type.
pub const TYPE: FieldType = FieldType::Float;

crate::registry_entry! {
    Float: "float", order 40
}

impl TypeSpec for Float {
    fn field_type(&self) -> FieldType {
        TYPE
    }

    fn filter_class(&self) -> crate::model::types::FilterClass {
        crate::model::types::FilterClass::Number
    }

    fn api_name(&self) -> &'static str {
        "float"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["decimal"]
    }

    fn coerce(&self, coll: &str, f: &Field, v: Value) -> ApiResult<Value> {
        coerce_decimal(coll, f, &v)
    }
}
