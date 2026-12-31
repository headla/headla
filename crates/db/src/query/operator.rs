//! The SQL of a filter operator. The operators are a registry (`operators/`, one module per operator, each with
//! `pub static ENTRY`); `headla_core::items::operators` describes the same ids for people. A new operator is a
//! module in each. The filter JSON is public API, so the SQL of an operator never changes without the golden
//! file `tests/operator_sql.golden.txt` changing with it.

use headla_core::items::unknown;
use headla_core::*;
use sea_query::Condition;
use serde_json::Value;

/// A filter operator on one column.
pub trait OperatorSql: Entry {
    /// `{op: right}` on field `f` of table alias `alias`, as a condition (or why not).
    fn condition(&self, alias: &str, f: &Field, right: &Value) -> ApiResult<Condition>;
}

/// The entry of an operator: `operator_sql!(id, order)`, with `fn run(alias, f, right)` in the module.
macro_rules! operator_sql {
    ($id:literal, $order:literal) => {
        /// The operator.
        #[derive(Debug)]
        pub struct Op;

        pub static ENTRY: Op = Op;

        impl headla_core::Entry for Op {
            fn id(&self) -> &'static str {
                $id
            }

            fn order(&self) -> u16 {
                $order
            }
        }

        impl $crate::query::operator::OperatorSql for Op {
            fn condition(
                &self,
                alias: &str,
                f: &headla_core::Field,
                right: &serde_json::Value,
            ) -> headla_core::ApiResult<sea_query::Condition> {
                run(alias, f, right)
            }
        }
    };
}

pub(crate) use operator_sql;

/// Compile `{op: right}` on field `f` of table alias `alias`.
pub(crate) fn operator(alias: &str, f: &Field, op: &str, right: &Value) -> ApiResult<Condition> {
    match super::operators::shared().get(op) {
        Some(operator) => operator.condition(alias, f, right),
        None => Err(ApiError::invalid_query(unknown::filter_operator(op))),
    }
}
