//! Two small bodies of the model routes: the order the fields are to have (`PUT /fields/:collection`) and `?preview=true`, with the
//! answer of a preview.

use headla_core::*;
use headla_services::Place;
use serde_json::Value;

/// `PUT /fields/:collection`: the names of the fields, in the order they are to have.
pub fn field_order(b: &Value) -> ApiResult<Vec<String>> {
    let list = b
        .get("fields")
        .and_then(|v| v.as_array())
        .ok_or_else(|| ApiError::invalid_payload("\"fields\" has to be a list of field names."))?;
    list.iter()
        .map(|v| {
            v.as_str().map(String::from).ok_or_else(|| {
                ApiError::invalid_payload("\"fields\" has to be a list of field names.")
            })
        })
        .collect()
}

/// `PUT /collections`: every collection once, in the order it is to stand, and the folder it moves to when it names one.
pub fn collection_order(b: &Value) -> ApiResult<Vec<Place>> {
    let bad = || ApiError::invalid_payload("\"collections\" has to be a list of collections.");
    let list = b
        .get("collections")
        .and_then(Value::as_array)
        .ok_or_else(bad)?;
    list.iter()
        .map(|v| {
            let collection = v
                .get("collection")
                .and_then(Value::as_str)
                .ok_or_else(bad)?;
            let group = match v.get("group") {
                None | Some(Value::Null) => None,
                Some(g) => Some(g.as_str().ok_or_else(bad)?.to_string()),
            };
            Ok(Place {
                collection: collection.to_string(),
                group,
            })
        })
        .collect()
}

/// `?preview=true`: show the SQL a change would run instead of running it.
#[derive(Debug, serde::Deserialize, utoipa::IntoParams)]
#[into_params(parameter_in = Query)]
pub struct Preview {
    /// `true`: answer with the SQL the change would run instead of running it.
    #[param(value_type = Option<bool>)]
    pub preview: Option<String>,
}

impl Preview {
    pub fn wanted(&self) -> bool {
        matches!(self.preview.as_deref(), Some("true" | "1"))
    }
}

/// The SQL a change would run, as the answer of `?preview=true`.
pub fn sql_preview(sql: Vec<String>) -> Value {
    serde_json::to_value(headla_wire::model::SqlPreview { sql }).unwrap_or(Value::Null)
}
