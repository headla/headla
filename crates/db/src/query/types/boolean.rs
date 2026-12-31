//! The SQL of the `boolean` field type: true or false.

use crate::query::types::TypeSql;
use crate::query::value::{boolean, not_a};
use headla_core::items::search::Shape;
use headla_core::{Field, FieldType};
use sea_query::{ColumnDef, Expr, ExprTrait};
use serde_json::Value;

headla_core::registry_entry! {
    /// The type.
    Ty: "boolean", order 50
}

impl TypeSql for Ty {
    fn field_type(&self) -> FieldType {
        FieldType::Boolean
    }

    fn pg_type(&self) -> &'static str {
        "boolean"
    }

    fn column(&self, c: &mut ColumnDef) {
        c.boolean();
    }

    fn search(&self, col: Expr, term: &Shape, _field: &Field) -> Option<Expr> {
        term.boolean.map(|b| col.eq(Expr::val(b)))
    }
    fn typed_value(&self, v: &Value) -> Result<Expr, String> {
        Ok(Expr::val(boolean(v).ok_or_else(|| not_a(v, "true or false"))?))
    }
}
