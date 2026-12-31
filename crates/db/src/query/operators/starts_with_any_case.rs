//! The `_starts_with_any_case` filter operator.

use crate::query::operator_support::text;
use headla_core::*;
use sea_query::Condition;
use serde_json::Value;

crate::query::operator::operator_sql!("_starts_with_any_case", 112);

fn run(alias: &str, f: &Field, right: &Value) -> ApiResult<Condition> {
    text(alias, f, right, (true, "left(lower($1::text), length($2)) = lower($2)"))
}
