//! The `o2o` field type: a one-to-one relation seen from the side that holds the key: the id of one item of another
//! collection, kept with a foreign key and a `UNIQUE` constraint so no two items can hold the same target.

use crate::model::type_support::KeyType;
use crate::model::types::FieldType;

/// The stored type.
pub const TYPE: FieldType = FieldType::O2o;

pub static ENTRY: KeyType = KeyType::new("o2o", 93, TYPE);
