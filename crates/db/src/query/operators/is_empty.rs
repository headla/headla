//! The `_is_empty` filter operator (null or an empty text, list or object).

use crate::query::operator_support::emptiness;
use headla_core::*;
use sea_query::Condition;
use serde_json::Value;

crate::query::operator::operator_sql!("_is_empty", 106);

fn run(alias: &str, f: &Field, right: &Value) -> ApiResult<Condition> {
    emptiness(alias, f, right, ("_is_empty", true))
}
