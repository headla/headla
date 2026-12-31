//! The SQL of `today`: the start of today in the project's time zone (`auth.today()`, from the claims of the request), or of the day
//! some whole days away. The days are counted on the zone's calendar, so a day of 23 or 25 hours counts as one, and a day whose
//! midnight the clock skips or shows twice still starts at its own first moment (`auth.day_start()`).

use headla_core::items::variables::today::offset_days;
use sea_query::Expr;
use serde_json::Value;

headla_core::registry_entry! {
    /// The variable.
    Today: "today", order 50
}

/// The start of the day `$1` days from today; `$1` is a whole number the core has read, never text of the request.
const MOVED: &str = "auth.day_start((now() AT TIME ZONE auth.time_zone())::date + $1)";

impl super::VariableSql for Today {
    fn pg_type(&self) -> &'static str {
        "timestamptz"
    }

    fn expression(&self, call: &Value) -> Expr {
        match offset_days(call) {
            Some(days) => Expr::cust_with_values(MOVED, [days]),
            None => Expr::cust("auth.today()"),
        }
    }
}
