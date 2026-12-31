//! The SQL of `auth.person`: one field of the signed-in person, from the claims of the request (`rls/claims.rs`).

use headla_core::items::variables::auth_person::listed_field;
use sea_query::Expr;
use serde_json::Value;

headla_core::registry_entry! {
    /// The variable.
    AuthPerson: "auth.person", order 15
}

impl super::VariableSql for AuthPerson {
    fn pg_type(&self) -> &'static str {
        "text"
    }

    /// The name in the SQL is the one of the fixed list, never the text of `call`; a call the core would refuse has no value.
    fn expression(&self, call: &Value) -> Expr {
        match call.get("field").and_then(listed_field) {
            Some(field) => Expr::cust(format!("auth.me('{field}')")),
            None => Expr::cust("NULL"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::query::variables::VariableSql;
    use sea_query::{PostgresQueryBuilder, Query};
    use serde_json::json;

    /// Closest test: `a_field_outside_the_list_is_refused` in `tests/rule_variables.rs`. The core refuses such a call before it comes
    /// here, so what this side makes of one can only be asked directly.
    #[test]
    fn text_outside_the_list_never_becomes_sql() {
        let sql = |call: Value| {
            let value = ENTRY.expression(&call);
            Query::select().expr(value).to_string(PostgresQueryBuilder)
        };
        let named = |field: &str| sql(json!({"_fn": "auth.person", "field": field}));
        assert_eq!(named("email"), "SELECT auth.me('email')");
        assert_eq!(named("email') OR true --"), "SELECT NULL");
        assert_eq!(sql(json!({"_fn": "auth.person"})), "SELECT NULL");
    }
}
