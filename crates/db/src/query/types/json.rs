//! The SQL of the `json` field type: any JSON value.

use crate::query::types::TypeSql;
use headla_core::items::search::Shape;
use headla_core::{Field, FieldType};
use sea_query::{ColumnDef, Expr, ExprTrait};
use serde_json::Value;

headla_core::registry_entry! {
    /// The type.
    Ty: "json", order 70
}

impl TypeSql for Ty {
    fn field_type(&self) -> FieldType {
        FieldType::Json
    }

    fn pg_type(&self) -> &'static str {
        "jsonb"
    }

    fn column(&self, c: &mut ColumnDef) {
        c.json_binary();
    }

    fn search(&self, col: Expr, term: &Shape, _field: &Field) -> Option<Expr> {
        Some(super::ilike(col.cast_as("text"), &term.text))
    }
    fn typed_value(&self, v: &Value) -> Result<Expr, String> {
        Ok(Expr::val(v.clone()).cast_as("jsonb"))
    }
    fn sort_expr(&self, col: Expr) -> Expr {
        col.cast_as("text")
    }
    fn contains_template(&self) -> &'static str {
        "($1 @> jsonb_build_array($2::text) OR strpos($1::text, $2) > 0)"
    }
}
