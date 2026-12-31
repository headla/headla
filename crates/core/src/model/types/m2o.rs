//! The `m2o` field type: a many-to-one relation: the id of an item of another collection.

use crate::model::type_support::KeyType;
use crate::model::types::FieldType;

/// The stored type.
pub const TYPE: FieldType = FieldType::M2o;

pub static ENTRY: KeyType = KeyType::new("m2o", 90, TYPE);
