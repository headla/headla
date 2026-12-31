//! The SQL of the variables a rule or filter can name (`{"_fn": "auth.uid"}`, issue #1094): one module per variable in this folder,
//! each with `pub static ENTRY` of a type that implements [`VariableSql`]; the list is generated from the folder
//! (`headla-registry-build`), so a new variable is a new file here (and one in `headla-core` that describes it) and edits no
//! existing one. Row rules become the text of database policies, so the SQL of a variable never changes by accident:
//! `tests/rule_variables.rs` holds it.

use headla_core::items::variables::VariableSpec;
use headla_core::{ApiError, ApiResult, Entry, Registry};
use sea_query::{Expr, ExprTrait};
use serde_json::Value;
use std::sync::OnceLock;

/// A variable on the database side.
pub trait VariableSql: Entry {
    /// The PostgreSQL type of the expression.
    fn pg_type(&self) -> &'static str;

    /// The SQL of the variable as `call` (the whole object, which the core has accepted) names it. Text of `call` never becomes SQL
    /// text; it is bound.
    fn expression(&self, call: &Value) -> Expr;

    /// Can every value of the variable be cast to `column`, the type of a column (that of a link is the type of the keys it points
    /// at)? Text and the own type of the variable, unless its module names more. PostgreSQL has a cast from text to every type, but it
    /// fails on text of another form, and with it each read of a collection whose rule makes it (issues #1175, #1224, #1288).
    fn casts_to(&self, column: &str) -> bool {
        column == "text" || column == self.pg_type()
    }
}

/// The entry of a variable that is one fixed SQL expression: `variable_sql!(Type: id, order, sql, the type of the sql)`, and the
/// function that answers `casts_to` when the variable fits more than the default of [`VariableSql::casts_to`].
macro_rules! variable_sql {
    ($ty:ident: $id:literal, $order:literal, $sql:literal, $pg_type:literal $(, casts_to: $fits:path)?) => {
        headla_core::registry_entry! {
            /// The variable.
            $ty: $id, order $order
        }

        impl $crate::query::variables::VariableSql for $ty {
            fn pg_type(&self) -> &'static str {
                $pg_type
            }

            fn expression(&self, _call: &serde_json::Value) -> sea_query::Expr {
                sea_query::Expr::cust($sql)
            }

            $(
                fn casts_to(&self, column: &str) -> bool {
                    $fits(column)
                }
            )?
        }
    };
}

pub(crate) use variable_sql;

include!(concat!(env!("OUT_DIR"), "/variables.rs"));

/// The built-in variables as one shared registry.
pub fn shared() -> &'static Registry<dyn VariableSql> {
    static SHARED: OnceLock<Registry<dyn VariableSql>> = OnceLock::new();
    SHARED.get_or_init(|| Registry::new(entries()))
}

/// The SQL of `variable` as `call` names it.
pub(super) fn expression(variable: &dyn VariableSpec, call: &Value) -> ApiResult<Expr> {
    Ok(sql_of(shared(), variable)?.expression(call))
}

/// The SQL of `variable` as `call` names it, cast to `column`, the type of a column; None when the variable can't be compared with
/// such a column.
pub(super) fn cast_to(
    variable: &dyn VariableSpec,
    call: &Value,
    column: &'static str,
) -> ApiResult<Option<Expr>> {
    let sql = sql_of(shared(), variable)?;
    Ok(sql
        .casts_to(column)
        .then(|| sql.expression(call).cast_as(column)))
}

/// The entry of `variable` in `variables`. When it has none, the rule or filter is refused as a server fault, never run without it.
fn sql_of(
    variables: &Registry<dyn VariableSql>,
    variable: &dyn VariableSpec,
) -> ApiResult<&'static dyn VariableSql> {
    let id = variable.id();
    variables.get(id).ok_or_else(|| {
        tracing::error!(variable = id, "a variable has no SQL");
        ApiError::internal(format!("the variable {id} has no SQL"))
    })
}

#[cfg(test)]
#[path = "registry_tests.rs"]
mod tests;
