//! The `_not_in` filter operator.

use crate::query::operator_support::membership;
use headla_core::*;
use sea_query::Condition;
use serde_json::Value;

crate::query::operator::operator_sql!("_not_in", 103);

fn run(alias: &str, f: &Field, right: &Value) -> ApiResult<Condition> {
    membership(alias, f, false, right)
}
