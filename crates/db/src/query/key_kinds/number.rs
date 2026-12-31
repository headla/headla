//! The SQL of the `number` kind of key: a `bigserial` key column; a link keeps the column of its field (`bigint`).

use super::KeyKindSql;
use headla_core::Key;
use sea_query::Expr;

headla_core::registry_entry! {
    /// Whole-number keys.
    Number: "number", order 0
}

impl KeyKindSql for Number {
    fn primary_type(&self) -> &'static str {
        "bigserial"
    }

    fn link_type(&self) -> Option<&'static str> {
        None
    }

    fn bound(&self, key: Key) -> Option<Expr> {
        key.number().map(Expr::val)
    }
}
