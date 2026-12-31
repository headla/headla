//! The `_in` filter operator (a list of values or `auth.roles()`).

use crate::query::operator_support::membership;
use headla_core::*;
use sea_query::Condition;
use serde_json::Value;

crate::query::operator::operator_sql!("_in", 102);

fn run(alias: &str, f: &Field, right: &Value) -> ApiResult<Condition> {
    membership(alias, f, true, right)
}
