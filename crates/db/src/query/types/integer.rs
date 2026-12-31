//! The SQL of the `integer` field type: whole numbers.

use crate::query::types::TypeSql;
use crate::query::value::{integer, not_a};
use headla_core::items::search::Shape;
use headla_core::{Field, FieldType};
use sea_query::{ColumnDef, Expr, ExprTrait};
use serde_json::Value;

headla_core::registry_entry! {
    /// The type.
    Ty: "integer", order 30
}

impl TypeSql for Ty {
    fn field_type(&self) -> FieldType {
        FieldType::Integer
    }

    fn pg_type(&self) -> &'static str {
        "bigint"
    }

    fn column(&self, c: &mut ColumnDef) {
        c.big_integer();
    }

    fn typed_value(&self, v: &Value) -> Result<Expr, String> {
        Ok(Expr::val(integer(v).ok_or_else(|| not_a(v, "a whole number"))?))
    }
    fn search(&self, col: Expr, term: &Shape, _field: &Field) -> Option<Expr> {
        term.integer.map(|n| col.eq(Expr::val(n)))
    }
}
