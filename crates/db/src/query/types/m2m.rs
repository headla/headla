//! The SQL of the `m2m` field type: none. The field has no column (`TypeSql` of a field the table does not hold); what
//! it shows is read from the rows of another collection. A value never reaches a column.

use crate::query::type_support::NoColumn;
use headla_core::FieldType;

pub static ENTRY: NoColumn = NoColumn::new("m2m", 92, FieldType::M2m, "A many-to-many");
