//! The SQL of the field types: one module per type in this folder, each with `pub static ENTRY` of a type that
//! implements `TypeSql` (the PostgreSQL type, the column, how a JSON value is bound, how the type is searched
//! and sorted). The list is generated from the folder (`headla-registry-build`); the description of each type is
//! the module of the same name in `headla-core`. A new type is a module in each.

use headla_core::items::search::{like_escaped, Shape};
use headla_core::{Entry, Field, FieldType, Registry};
use sea_query::{ColumnDef, Expr};
use serde_json::Value;
use std::sync::OnceLock;

/// A field type on the database side.
pub trait TypeSql: Entry {
    /// The value of the enum this entry describes.
    fn field_type(&self) -> FieldType;

    /// The PostgreSQL type of the column (also the cast of a function value).
    fn pg_type(&self) -> &'static str;

    /// The column type in `CREATE TABLE` and `ADD COLUMN`.
    fn column(&self, c: &mut ColumnDef);

    /// A JSON value (not null) as a typed SQL value, always bound; or what is wrong with it.
    fn typed_value(&self, v: &Value) -> Result<Expr, String>;

    /// The condition that a term of the search finds this column (`term` says what the term could be besides text, `field` is the
    /// column's field); None when the type is not searched by it.
    fn search(&self, _col: Expr, _term: &Shape, _field: &Field) -> Option<Expr> {
        None
    }

    /// The weight of this column in the rank of a searched list (issue #29: `A` the most, `D` the least, as `setweight` takes them); None when
    /// the type is not ranked.
    fn rank_weight(&self) -> Option<char> {
        None
    }

    /// Is the column also matched by its words through a `tsvector`, with a GIN index made with the field (issue #29)? A long text is.
    fn full_text(&self) -> bool {
        false
    }

    /// Does a text search use a trigram index on the column (issue #105)? A text type does.
    fn trigram(&self) -> bool {
        false
    }

    /// Is the column read as text (`CAST(col AS text)`) so that the number keeps every digit it was written with? A decimal is.
    fn exact_text(&self) -> bool {
        false
    }

    /// The column as it is sorted.
    fn sort_expr(&self, col: Expr) -> Expr {
        col
    }

    /// The template of `_contains` (`$1` the column, `$2` the text).
    fn contains_template(&self) -> &'static str {
        "strpos($1::text, $2) > 0"
    }
}

include!(concat!(env!("OUT_DIR"), "/types.rs"));

/// The built-in types, as a registry of their own.
pub fn builtin() -> Registry<dyn TypeSql> {
    Registry::new(entries())
}

/// The built-in types as one shared value.
pub fn shared() -> &'static Registry<dyn TypeSql> {
    static SHARED: OnceLock<Registry<dyn TypeSql>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

/// The entry of a type (a test makes sure every type has one).
pub fn of(kind: FieldType) -> &'static dyn TypeSql {
    shared()
        .all()
        .iter()
        .copied()
        .find(|t| t.field_type() == kind)
        .unwrap_or(&string::ENTRY)
}

/// The stored names of the types whose values are exact decimals (`TypeSql::exact_text`), as the registry gives them.
pub(crate) fn exact_names() -> Vec<&'static str> {
    let exact = shared().all().iter().filter(|t| t.exact_text());
    exact.map(|t| t.id()).collect()
}

/// `col ILIKE '%text%'`, the text matched as typed (the `LIKE` characters in it mean themselves). A trigram index on the column answers it.
pub fn ilike(col: Expr, text: &str) -> Expr {
    Expr::cust_with_exprs(
        "$1 ILIKE $2",
        [col, Expr::val(format!("%{}%", like_escaped(text)))],
    )
}

/// The column of field `f` (without the relation).
pub fn column_of(f: &Field) -> ColumnDef {
    let mut c = ColumnDef::new(sea_query::Alias::new(f.field.as_str()));
    of(f.field_type).column(&mut c);
    c
}

#[cfg(test)]
#[path = "types_tests.rs"]
mod tests;
