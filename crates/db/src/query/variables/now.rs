//! The SQL of `now`: the start of the transaction, or the moment some minutes, hours or days (of 24 hours, as every connection
//! works in UTC) away from it (issue #1136).

use headla_core::items::variables::now::{offset_of, Unit};
use sea_query::Expr;
use serde_json::Value;

headla_core::registry_entry! {
    /// The variable.
    Now: "now", order 40
}

impl super::VariableSql for Now {
    fn pg_type(&self) -> &'static str {
        "timestamptz"
    }

    fn expression(&self, call: &Value) -> Expr {
        match offset_of(call) {
            Some(offset) => Expr::cust_with_values(moved_by(offset.unit), [offset.amount]),
            _ => Expr::cust("now()"),
        }
    }
}

/// The moment `$1` of `unit` from now; `$1` is a whole number the core has read, never text of the request.
fn moved_by(unit: Unit) -> &'static str {
    match unit {
        Unit::Minutes => "now() + make_interval(mins => $1)",
        Unit::Hours => "now() + make_interval(hours => $1)",
        Unit::Days => "now() + make_interval(days => $1)",
    }
}
