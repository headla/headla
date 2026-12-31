//! The `_not_contains_any_case` filter operator.

use crate::query::operator_support::text;
use headla_core::*;
use sea_query::Condition;
use serde_json::Value;

crate::query::operator::operator_sql!("_not_contains_any_case", 110);

fn run(alias: &str, f: &Field, right: &Value) -> ApiResult<Condition> {
    text(alias, f, right, (false, "strpos(lower($1::text), lower($2)) > 0"))
}
