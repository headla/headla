//! The field types that differ only in their id, order and stored type (issue #531): a relation field with no column
//! (`m2m`, `o2m`, `o2o-inverse`) and a relation field whose column holds the key of a target (`m2o`, `o2o`). Each type
//! keeps its own module in `types/`, whose `ENTRY` is one of these. Not a registry entry itself.

use crate::error::ApiResult;
use crate::items::value::coerce_key;
use crate::model::types::{FieldType, FilterClass, TypeSpec};
use crate::model::Field;
use crate::registry::Entry;
use serde_json::Value;

/// A relation field with no column: the items it shows are read from another collection or a junction.
#[derive(Debug)]
pub struct NoColumnType {
    id: &'static str,
    order: u16,
    kind: FieldType,
}

impl NoColumnType {
    /// The type `kind` with its id and its place in the list.
    pub const fn new(id: &'static str, order: u16, kind: FieldType) -> Self {
        Self { id, order, kind }
    }
}

impl Entry for NoColumnType {
    fn id(&self) -> &'static str {
        self.id
    }

    fn order(&self) -> u16 {
        self.order
    }
}

impl TypeSpec for NoColumnType {
    fn field_type(&self) -> FieldType {
        self.kind
    }

    fn api_name(&self) -> &'static str {
        "alias"
    }

    fn is_relation(&self) -> bool {
        true
    }

    fn has_column(&self) -> bool {
        false
    }

    /// A value of the field is a nested change, read by the relation kind before it gets here.
    fn coerce(&self, _coll: &str, _f: &Field, v: Value) -> ApiResult<Value> {
        Ok(v)
    }
}

/// A relation field whose column holds the key of one item of another collection, so a filter on it picks items
/// (`FilterClass::Relation`).
#[derive(Debug)]
pub struct KeyType {
    id: &'static str,
    order: u16,
    kind: FieldType,
}

impl KeyType {
    /// The type `kind` with its id and its place in the list.
    pub const fn new(id: &'static str, order: u16, kind: FieldType) -> Self {
        Self { id, order, kind }
    }
}

impl Entry for KeyType {
    fn id(&self) -> &'static str {
        self.id
    }

    fn order(&self) -> u16 {
        self.order
    }
}

impl TypeSpec for KeyType {
    fn field_type(&self) -> FieldType {
        self.kind
    }

    fn filter_class(&self) -> FilterClass {
        FilterClass::Relation
    }

    fn api_name(&self) -> &'static str {
        "integer"
    }

    fn is_relation(&self) -> bool {
        true
    }

    fn coerce(&self, coll: &str, f: &Field, v: Value) -> ApiResult<Value> {
        coerce_key(coll, f, &v)
    }
}
