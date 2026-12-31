//! The `_neq` filter operator (different, a null counts as different, but not the missing value of a variable that then matches nothing).

use crate::query::operator_support::{compare, needs_value};
use headla_core::*;
use sea_query::{Condition, Expr, ExprTrait};
use serde_json::Value;

crate::query::operator::operator_sql!("_neq", 20);

fn run(alias: &str, f: &Field, right: &Value) -> ApiResult<Condition> {
    let different = if needs_value(right) {
        "($2 IS NOT NULL AND $1 IS DISTINCT FROM $2)"
    } else {
        "$1 IS DISTINCT FROM $2"
    };
    compare(alias, f, right, |c, v| Expr::cust_with_exprs(different, [c, v]), |c| c.is_not_null())
}
