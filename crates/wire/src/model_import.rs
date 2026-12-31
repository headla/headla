//! The answers of `GET /model/export` (the file a person keeps, which the handler builds from these shapes, #829) and of
//! `POST /model/import` (issue #459): what an import made, or with `?preview=true` the SQL it would run, and in both the
//! collections of the export it leaves as they are, with why.

use crate::access::{AccessPolicy, Grant, Role};
use crate::model::{Collection, Field};
use serde::Serialize;

/// An index of `GET /model/export`: the collection it is on, its name and its fields in order.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ExportedIndex {
    pub collection: String,
    pub name: String,
    pub fields: Vec<String>,
}

/// `GET /model/export`: every collection, field and index the caller may read, and the roles, access policies and grants they may see (a grant belongs to a role or an access policy, #1301).
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ModelExport {
    pub version: u32,
    pub collections: Vec<Collection>,
    pub fields: Vec<Field>,
    pub indexes: Vec<ExportedIndex>,
    pub roles: Vec<Role>,
    pub access_policies: Vec<AccessPolicy>,
    pub grants: Vec<Grant>,
}

/// A collection of the export that the import leaves as it is (it has another ID type in the project), and why.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct KeptCollection {
    pub collection: String,
    pub reason: String,
}

/// What an import did: the collections it made or changed (empty when the project held everything), and what it left.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ModelImported {
    pub collections: Vec<String>,
    pub kept: Vec<KeptCollection>,
}

/// What the import does to one collection: its name as the admin shows it, whether it is new, whether it is the link table of a
/// many-to-many, and how many fields, relations and indexes it gets.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ModelChange {
    pub collection: String,
    pub label: String,
    pub made: bool,
    pub link: bool,
    pub fields: u32,
    pub relations: u32,
    pub indexes: u32,
}

/// `?preview=true`: the SQL the import would run, what it would change per collection, and what it would leave.
#[derive(Debug, Clone, Default, PartialEq, Serialize)]
#[cfg_attr(feature = "openapi", derive(utoipa::ToSchema))]
pub struct ModelImportPreview {
    pub sql: Vec<String>,
    pub changes: Vec<ModelChange>,
    pub kept: Vec<KeptCollection>,
}

crate::json_read!(KeptCollection { collection, reason });

crate::json_read!(ModelImported {
    collections: default,
    kept: default
});

crate::json_read!(ModelChange {
    collection,
    label,
    made: default,
    link: default,
    fields: default,
    relations: default,
    indexes: default
});

crate::json_read!(ModelImportPreview {
    sql: default,
    changes: default,
    kept: default
});
