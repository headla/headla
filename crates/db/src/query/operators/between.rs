//! The `_between` filter operator (two bounds).

use crate::query::operator_support::range;
use headla_core::*;
use sea_query::Condition;
use serde_json::Value;

crate::query::operator::operator_sql!("_between", 104);

fn run(alias: &str, f: &Field, right: &Value) -> ApiResult<Condition> {
    range(alias, f, right, ("_between", false))
}
