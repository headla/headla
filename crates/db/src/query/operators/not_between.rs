//! The `_not_between` filter operator.

use crate::query::operator_support::range;
use headla_core::*;
use sea_query::Condition;
use serde_json::Value;

crate::query::operator::operator_sql!("_not_between", 105);

fn run(alias: &str, f: &Field, right: &Value) -> ApiResult<Condition> {
    range(alias, f, right, ("_not_between", true))
}
