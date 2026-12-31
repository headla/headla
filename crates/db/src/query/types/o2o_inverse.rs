//! The SQL of the `o2o-inverse` field type: none. The field has no column; the item it shows is read from the rows of another collection. A value never reaches a column.

use crate::query::type_support::NoColumn;
use headla_core::FieldType;

pub static ENTRY: NoColumn = NoColumn::new("o2o-inverse", 94, FieldType::O2oInverse, "A one-to-one");
