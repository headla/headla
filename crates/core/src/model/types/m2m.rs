//! The `m2m` field type: a many-to-many relation. The field has no column: the items it
//! shows are the ones a junction collection links to the item (`Field::junction_collection`).

use crate::model::type_support::NoColumnType;
use crate::model::types::FieldType;

/// The stored type.
pub const TYPE: FieldType = FieldType::M2m;

pub static ENTRY: NoColumnType = NoColumnType::new("m2m", 92, TYPE);
