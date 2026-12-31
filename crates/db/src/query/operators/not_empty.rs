//! The `_not_empty` filter operator.

use crate::query::operator_support::emptiness;
use headla_core::*;
use sea_query::Condition;
use serde_json::Value;

crate::query::operator::operator_sql!("_not_empty", 107);

fn run(alias: &str, f: &Field, right: &Value) -> ApiResult<Condition> {
    emptiness(alias, f, right, ("_not_empty", false))
}
