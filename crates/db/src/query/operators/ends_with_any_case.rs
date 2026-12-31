//! The `_ends_with_any_case` filter operator.

use crate::query::operator_support::text;
use headla_core::*;
use sea_query::Condition;
use serde_json::Value;

crate::query::operator::operator_sql!("_ends_with_any_case", 115);

fn run(alias: &str, f: &Field, right: &Value) -> ApiResult<Condition> {
    text(alias, f, right, (true, "right(lower($1::text), length($2)) = lower($2)"))
}
