//! The `_contains_any_case` filter operator (the text is in the value, any case).

use crate::query::operator_support::text;
use headla_core::*;
use sea_query::Condition;
use serde_json::Value;

crate::query::operator::operator_sql!("_contains_any_case", 30);

fn run(alias: &str, f: &Field, right: &Value) -> ApiResult<Condition> {
    text(alias, f, right, (true, "strpos(lower($1::text), lower($2)) > 0"))
}
