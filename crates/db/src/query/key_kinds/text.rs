//! The SQL of the `text` kind of key (issue #509): a `text` key column and link column; a key is bound as its text.

use super::KeyKindSql;
use headla_core::Key;
use sea_query::Expr;

headla_core::registry_entry! {
    /// Text keys given by the person.
    Text: "text", order 20
}

impl KeyKindSql for Text {
    fn primary_type(&self) -> &'static str {
        "text"
    }

    fn link_type(&self) -> Option<&'static str> {
        Some("text")
    }

    fn bound(&self, key: Key) -> Option<Expr> {
        matches!(key, Key::Text(_)).then(|| Expr::val(key.to_string()))
    }
}
