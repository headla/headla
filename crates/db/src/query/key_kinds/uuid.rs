//! The SQL of the `uuid` kind of key: a `uuid` key column and link column; a key is bound as its text cast to `uuid`.

use super::KeyKindSql;
use headla_core::Key;
use sea_query::Expr;

headla_core::registry_entry! {
    /// UUID keys.
    Uuid: "uuid", order 10
}

impl KeyKindSql for Uuid {
    fn primary_type(&self) -> &'static str {
        "uuid"
    }

    fn link_type(&self) -> Option<&'static str> {
        Some("uuid")
    }

    fn bound(&self, key: Key) -> Option<Expr> {
        key.uuid()
            .map(|u| Expr::cust_with_exprs("CAST($1 AS uuid)", [Expr::val(u.to_string())]))
    }
}
