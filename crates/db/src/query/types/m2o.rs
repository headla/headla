//! The SQL of the `m2o` field type: the id of an item of another collection.

use crate::query::type_support::IdColumn;
use headla_core::FieldType;

pub static ENTRY: IdColumn = IdColumn::new("m2o", 90, FieldType::M2o);
