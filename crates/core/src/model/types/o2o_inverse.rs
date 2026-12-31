//! The `o2o-inverse` field type: a one-to-one relation seen from the side without the key. The field has no column: the
//! item it shows is the one row of another collection whose key field (`Field::related_field`) holds the key of this item.

use crate::model::type_support::NoColumnType;
use crate::model::types::FieldType;

/// The stored type.
pub const TYPE: FieldType = FieldType::O2oInverse;

pub static ENTRY: NoColumnType = NoColumnType::new("o2o-inverse", 94, TYPE);
