//! The `_eq` filter operator (equal, or null for a null value).

use crate::query::operator_support::compare;
use headla_core::*;
use sea_query::{Condition, ExprTrait};
use serde_json::Value;

crate::query::operator::operator_sql!("_eq", 10);

fn run(alias: &str, f: &Field, right: &Value) -> ApiResult<Condition> {
    compare(alias, f, right, |c, v| c.eq(v), |c| c.is_null())
}
