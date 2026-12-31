//! The SQL of the `o2o` field type: the id of an item of another collection, with a `UNIQUE` constraint on the column (set by the field).

use crate::query::type_support::IdColumn;
use headla_core::FieldType;

pub static ENTRY: IdColumn = IdColumn::new("o2o", 93, FieldType::O2o);
