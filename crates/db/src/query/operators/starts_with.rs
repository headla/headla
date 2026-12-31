//! The `_starts_with` filter operator.

use crate::query::operator_support::text;
use headla_core::*;
use sea_query::Condition;
use serde_json::Value;

crate::query::operator::operator_sql!("_starts_with", 40);

fn run(alias: &str, f: &Field, right: &Value) -> ApiResult<Condition> {
    text(alias, f, right, (true, "left($1::text, length($2)) = $2"))
}
