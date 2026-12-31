//! Relations as the API sends and receives them: the list of links of a collection, the body of `POST /relations`, and the body
//! of `POST /relations/convert`.

use headla_core::model::recipes::RelationRequest;
use headla_core::*;
use headla_services::SeenCollection;
use headla_wire::model as wire;
use serde_json::Value;

/// Every relation field of a collection that holds the link (a many-to-one); the fields that read the other side are in `/fields`.
/// Only a collection of the caller's `model_view` is answered, so a link names no collection the caller may not see; a link whose
/// target the view hid (no `related_collection`) is left out (issue #743).
pub fn relation_wire(c: &SeenCollection) -> Vec<wire::Relation> {
    c.fields
        .iter()
        .filter(|f| f.field_type.is_relation() && f.has_column())
        .filter(|f| f.related_collection.is_some())
        .map(|f| wire::Relation {
            collection: c.collection.clone(),
            field: f.field.clone(),
            related_collection: f.related_collection.clone(),
            schema: wire::RelationSchema {
                on_delete: f
                    .on_delete
                    .unwrap_or(headla_core::model::relations::DeleteRule::SetNull)
                    .sql()
                    .to_string(),
            },
        })
        .collect()
}

/// The links of a collection, as JSON.
pub fn relation_json(c: &SeenCollection) -> Vec<Value> {
    let links = relation_wire(c);
    links
        .iter()
        .map(|l| serde_json::to_value(l).unwrap_or(Value::Null))
        .collect()
}

/// `POST /relations`: the kind (`m2o`, `o2m`, `m2m`), the two collections, and the names the kind needs.
pub fn relation_request(b: &Value) -> ApiResult<(String, RelationRequest)> {
    let text = |k: &str| {
        b.get(k)
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
    };
    let need = |k: &str| {
        text(k)
            .filter(|s| !s.is_empty())
            .ok_or_else(|| ApiError::invalid_payload(format!("\"{k}\" is required.")))
    };
    Ok((
        need("kind")?,
        RelationRequest {
            collection: need("collection")?,
            related: need("related")?,
            field: text("field"),
            junction: text("junction"),
            junction_id_type: text("junction_id_type").filter(|s| !s.is_empty()),
            alias: text("alias").filter(|s| !s.is_empty()),
            required: b.get("required").and_then(Value::as_bool).unwrap_or(false),
            on_delete: text("on_delete").filter(|s| !s.is_empty()),
        },
    ))
}

/// `POST /relations/convert`: the collection, the many-to-one field to make one-to-one, and the optional alias on the other side.
pub fn conversion_request(b: &Value) -> ApiResult<(String, String, Option<String>)> {
    let text = |k: &str| {
        b.get(k)
            .and_then(|v| v.as_str())
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
    };
    let need =
        |k: &str| text(k).ok_or_else(|| ApiError::invalid_payload(format!("\"{k}\" is required.")));
    Ok((need("collection")?, need("field")?, text("alias")))
}
