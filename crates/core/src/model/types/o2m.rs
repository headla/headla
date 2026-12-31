//! The `o2m` field type: a one-to-many relation seen from the "one" side. The field has no column: the items it
//! shows are the rows of another collection that hold the key of the item (`Field::related_field`).

use crate::model::type_support::NoColumnType;
use crate::model::types::FieldType;

/// The stored type.
pub const TYPE: FieldType = FieldType::O2m;

pub static ENTRY: NoColumnType = NoColumnType::new("o2m", 91, TYPE);
