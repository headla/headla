//! The SQL of the kinds of key (issue #976): one module per kind in this folder, each with `pub static ENTRY` of a type that
//! implements [`KeyKindSql`] (the type of a key column, the type of a link column, how a key is bound). The list is generated
//! from the folder (`headla-registry-build`); what each kind is is the module of the same name in `headla-core`
//! (`model/key_kinds`). A new kind is a module in each.

use headla_core::model::id_types::KeyKind;
use headla_core::{Entry, Key, Registry};
use sea_query::Expr;
use std::sync::OnceLock;

/// A kind of key on the database side.
pub trait KeyKindSql: Entry {
    /// The SQL type of the `id` column of a collection with keys of this kind (`bigserial`, `uuid`).
    fn primary_type(&self) -> &'static str;

    /// The SQL type of a link column that holds keys of this kind; None when the link column keeps the type of its field.
    fn link_type(&self) -> Option<&'static str>;

    /// The key as a bound SQL value of the key column's type; None when `key` is not of this kind.
    fn bound(&self, key: Key) -> Option<Expr>;
}

include!(concat!(env!("OUT_DIR"), "/key_kinds.rs"));

/// The built-in kinds, as one shared registry.
pub fn shared() -> &'static Registry<dyn KeyKindSql> {
    static SHARED: OnceLock<Registry<dyn KeyKindSql>> = OnceLock::new();
    SHARED.get_or_init(|| Registry::new(entries()))
}

/// The SQL of `kind` (a test makes sure every kind has its SQL).
pub fn of(kind: KeyKind) -> &'static dyn KeyKindSql {
    in_kinds(shared(), kind)
}

/// The SQL of `kind` in `kinds`. When `kinds` has none, an error is logged and [`Missing`] stands in, never another kind's SQL
/// (issue #1047): a table, a column or a cast of its type is refused by the database, and it binds no key.
pub(super) fn in_kinds(kinds: &Registry<dyn KeyKindSql>, kind: KeyKind) -> &'static dyn KeyKindSql {
    kinds.get(kind.id()).unwrap_or_else(|| {
        tracing::error!(kind = kind.id(), "a kind of key has no SQL");
        &MISSING
    })
}

/// The stand-in for the SQL of a kind that has none: its column type is no SQL type, so it fails loudly where it is used.
struct Missing;

static MISSING: Missing = Missing;

/// The column type of [`Missing`]: no type the database knows.
const MISSING_TYPE: &str = "missing_key_kind_sql";

impl Entry for Missing {
    fn id(&self) -> &'static str {
        "missing"
    }
}

impl KeyKindSql for Missing {
    fn primary_type(&self) -> &'static str {
        MISSING_TYPE
    }

    fn link_type(&self) -> Option<&'static str> {
        Some(MISSING_TYPE)
    }

    fn bound(&self, _key: Key) -> Option<Expr> {
        None
    }
}

#[cfg(test)]
mod key_kinds_tests;
