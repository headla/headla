//! API filters, search and sort as sea-query expressions. Values are bound
//! as typed parameters; identifiers come from the (validated) schema.

mod check;
pub mod full_text;
mod key;
pub(crate) mod key_kinds;
pub mod keyset;
mod operator;
mod operator_support;
mod operators;
mod order;
mod to_sql;
pub(crate) mod type_support;
pub(crate) mod types;
mod value;
mod variables;

#[cfg(test)]
#[path = "no_column_tests.rs"]
mod no_column_tests;
#[cfg(test)]
#[path = "query_tests.rs"]
mod tests;

pub use check::check_by_cursor;
pub use full_text::rank_expr;
pub use key::{key_eq, key_in, key_value};
pub use order::{any_titled, apply_order, apply_order_in, goes_through, search_cond, SearchedLink};
pub use to_sql::{condition_sql, filter_cond, render_condition};
pub(crate) use value::link_column_type;
pub use value::{typed_value, typed_value_of, ValueError};

use headla_core::FieldType;
use sea_query::{Alias, Expr};

/// `table.column` (or `alias.column`).
pub fn tcol(table: &str, field: &str) -> Expr {
    Expr::col((Alias::new(table), Alias::new(field)))
}

/// Refuse a field that has no column where a column is needed (a filter, a sort, an aggregate).
pub(crate) fn needs_column(f: &headla_core::Field, what: &str) -> headla_core::ApiResult<()> {
    if f.has_column() {
        return Ok(());
    }
    Err(headla_core::ApiError::invalid_query(format!(
        "Can't {what} \"{}\": it is read from other items and has no value of its own.",
        f.field
    )))
}

/// PostgreSQL column type of a field type.
pub fn pg_type(kind: FieldType) -> &'static str {
    types::of(kind).pg_type()
}
