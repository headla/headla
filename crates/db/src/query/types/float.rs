//! The SQL of the `float` field type: numbers with decimals, exact (issue #253). The column is `numeric`, a value is bound as the text
//! it is written as and cast on the way in, and the row is read with the number as text, so no step is a binary float.

use crate::query::types::TypeSql;
use headla_core::items::decimal::Decimal;
use headla_core::items::search::Shape;
use headla_core::{Field, FieldType};
use sea_query::{ColumnDef, Expr, ExprTrait};
use serde_json::Value;

headla_core::registry_entry! {
    /// The type.
    Ty: "float", order 40
}

/// `CAST($1 AS numeric)` with the decimal bound as its text.
fn numeric(d: &Decimal) -> Expr {
    Expr::val(d.text()).cast_as("numeric")
}

impl TypeSql for Ty {
    fn field_type(&self) -> FieldType {
        FieldType::Float
    }

    fn pg_type(&self) -> &'static str {
        "numeric"
    }

    fn column(&self, c: &mut ColumnDef) {
        c.custom("numeric");
    }

    fn typed_value(&self, v: &Value) -> Result<Expr, String> {
        Decimal::of_value(v)
            .map(|d| numeric(&d))
            .ok_or_else(|| crate::query::value::not_a(v, "a decimal number"))
    }

    fn search(&self, col: Expr, term: &Shape, _field: &Field) -> Option<Expr> {
        term.number.as_ref().map(|n| col.eq(Expr::val(n.clone()).cast_as("numeric")))
    }

    fn exact_text(&self) -> bool {
        true
    }
}

#[cfg(test)]
#[path = "float_tests.rs"]
mod tests;
