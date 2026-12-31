//! The relations as the API shows them (`GET /relations`, and the answer of a relation that was made or converted). `model` names
//! these too, so a reader finds them beside the other model answers.

use serde::Serialize;

/// What happens to a link when its target goes.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct RelationSchema {
    pub on_delete: String,
}

/// One link (the field of a collection that holds the id of an item of another), as `GET /relations` shows it.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct Relation {
    pub collection: String,
    pub field: String,
    pub related_collection: Option<String>,
    pub schema: RelationSchema,
}

/// The kind of a relation that was made or converted, and the collections it changed.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct MadeRelation {
    /// `m2o`, `o2m`, `m2m` or `o2o`.
    pub kind: String,
    pub collections: Vec<String>,
}

crate::json_read!(RelationSchema { on_delete });

crate::json_read!(Relation {
    collection,
    field,
    related_collection: default,
    schema
});
