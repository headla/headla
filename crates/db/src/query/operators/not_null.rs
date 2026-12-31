//! The `_not_null` filter operator.

use crate::query::operator_support::{col, true_or_false};
use headla_core::*;
use sea_query::{Condition, ExprTrait};
use serde_json::Value;

crate::query::operator::operator_sql!("_not_null", 80);

fn run(alias: &str, f: &Field, right: &Value) -> ApiResult<Condition> {
    let c = col(alias, f);
    Ok(Condition::all().add(if true_or_false("_not_null", right)? {
        c.is_not_null()
    } else {
        c.is_null()
    }))
}
