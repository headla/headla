//! The `_contains` filter operator (the text is in the value, matching case).

use crate::query::operator_support::{contains_template, text};
use headla_core::*;
use sea_query::Condition;
use serde_json::Value;

crate::query::operator::operator_sql!("_contains", 108);

fn run(alias: &str, f: &Field, right: &Value) -> ApiResult<Condition> {
    text(alias, f, right, (true, contains_template(f)))
}
