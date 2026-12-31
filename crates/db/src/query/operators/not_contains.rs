//! The `_not_contains` filter operator.

use crate::query::operator_support::{contains_template, text};
use headla_core::*;
use sea_query::Condition;
use serde_json::Value;

crate::query::operator::operator_sql!("_not_contains", 109);

fn run(alias: &str, f: &Field, right: &Value) -> ApiResult<Condition> {
    text(alias, f, right, (false, contains_template(f)))
}
