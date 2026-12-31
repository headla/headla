//! The `dateTime` field type: a moment in time (also `timestamp`, `date`, `time`).

use crate::error::ApiResult;
use crate::items::value::coerce_date;
use crate::model::types::{FieldType, TypeSpec};
use crate::model::Field;
use serde_json::Value;

/// The stored type.
pub const TYPE: FieldType = FieldType::DateTime;

crate::registry_entry! {
    DateTime: "dateTime", order 60
}

impl TypeSpec for DateTime {
    fn field_type(&self) -> FieldType {
        TYPE
    }

    fn filter_class(&self) -> crate::model::types::FilterClass {
        crate::model::types::FilterClass::Date
    }

    fn api_name(&self) -> &'static str {
        "dateTime"
    }

    fn aliases(&self) -> &'static [&'static str] {
        &["timestamp", "date", "time"]
    }

    fn coerce(&self, coll: &str, f: &Field, v: Value) -> ApiResult<Value> {
        coerce_date(coll, f, v)
    }
}
