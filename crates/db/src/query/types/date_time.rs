//! The SQL of the `date_time` field type: a moment in time, found by a term that is a day.

use crate::query::type_support::CastColumn;
use headla_core::items::search::Shape;
use headla_core::FieldType;
use sea_query::{ColumnDef, Expr};

pub static ENTRY: CastColumn = CastColumn::new(
    ("dateTime", 60, FieldType::DateTime),
    "timestamptz",
    ColumnDef::timestamp_with_time_zone,
    search,
);

/// The column falls on the day of the term (from its midnight in UTC, for one day).
fn search(col: Expr, term: &Shape) -> Option<Expr> {
    term.day.as_ref().map(|day| {
        Expr::cust_with_exprs(
            "($1 >= CAST($2 AS timestamptz) AND $1 < CAST($2 AS timestamptz) + interval '1 day')",
            [col, Expr::val(format!("{day}T00:00:00Z"))],
        )
    })
}
