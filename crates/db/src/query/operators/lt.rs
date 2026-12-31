//! The `_lt` filter operator.

use crate::query::operator_support::compare;
use headla_core::*;
use sea_query::{Condition, Expr, ExprTrait};
use serde_json::Value;

crate::query::operator::operator_sql!("_lt", 60);

fn run(alias: &str, f: &Field, right: &Value) -> ApiResult<Condition> {
    compare(alias, f, right, |c, v| c.lt(v), |_| Expr::val(false))
}
