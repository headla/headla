//! The SQL of the `o2m` field type: none. The field has no column (`TypeSql` of a field the table does not hold); what
//! it shows is read from the rows of another collection. A value never reaches a column.

use crate::query::type_support::NoColumn;
use headla_core::FieldType;

pub static ENTRY: NoColumn = NoColumn::new("o2m", 91, FieldType::O2m, "A one-to-many");
