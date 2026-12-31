//! The `_is_null` filter operator (`true` for null, `false` for not null).

use crate::query::operator_support::{col, true_or_false};
use headla_core::*;
use sea_query::{Condition, ExprTrait};
use serde_json::Value;

crate::query::operator::operator_sql!("_is_null", 70);

fn run(alias: &str, f: &Field, right: &Value) -> ApiResult<Condition> {
    let c = col(alias, f);
    Ok(Condition::all().add(if true_or_false("_is_null", right)? {
        c.is_null()
    } else {
        c.is_not_null()
    }))
}
