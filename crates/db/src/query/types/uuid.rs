//! The SQL of the `uuid` field type: a UUID, found by a term that is a UUID and sorted by its text.

use crate::query::type_support::CastColumn;
use headla_core::items::search::Shape;
use headla_core::FieldType;
use sea_query::{ColumnDef, Expr, ExprTrait};

pub static ENTRY: CastColumn =
    CastColumn::new(("uuid", 80, FieldType::Uuid), "uuid", ColumnDef::uuid, search).sorted_as_text();

/// The column equals a term that is a UUID.
fn search(col: Expr, term: &Shape) -> Option<Expr> {
    term.uuid.as_ref().map(|u| col.eq(Expr::val(u.clone()).cast_as("uuid")))
}
