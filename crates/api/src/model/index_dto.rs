//! Indexes as the API sends and receives them (issue #222): an index on several fields, and the body of `POST /indexes/{collection}`.

use headla_core::{ApiError, ApiResult, Index};
use headla_wire::model as wire;
use serde_json::Value;

/// An index on several fields as the API shows it.
pub fn index_wire(i: &Index) -> wire::Index {
    wire::Index {
        name: i.name.clone(),
        fields: i.fields.clone(),
        unique: i.unique,
    }
}

/// `POST /indexes/{collection}`: the fields to index, in order (`{"fields": ["status", "views"]}`).
pub fn index_fields(b: &Value) -> ApiResult<Vec<String>> {
    let bad = || ApiError::field("fields", "\"fields\" has to be a list of field names.");
    b.get("fields")
        .and_then(Value::as_array)
        .ok_or_else(bad)?
        .iter()
        .map(|v| v.as_str().map(String::from).ok_or_else(bad))
        .collect()
}
