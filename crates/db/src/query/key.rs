//! The SQL of an item key (issues #286, #509): each key is bound by its kind (`query/key_kinds`, issue #976): a number as a whole
//! number, a UUID as its text cast to `uuid`, a text key as its text, so each key compares with the column of its collection.

use super::key_kinds::{in_kinds, shared, KeyKindSql};
use headla_core::{ApiError, ApiResult, Key, Registry};
use sea_query::{Expr, ExprTrait};

/// A key as a bound SQL value; an internal error when the SQL of its kind does not bind it (see [`bound_by`]).
pub fn key_value(key: Key) -> ApiResult<Expr> {
    key_value_in(shared(), key)
}

/// A key as the SQL of its kind in `kinds` binds it (the seam a test uses to bind under a registry that lacks a kind).
pub(super) fn key_value_in(kinds: &Registry<dyn KeyKindSql>, key: Key) -> ApiResult<Expr> {
    bound_by(in_kinds(kinds, key.kind()), key)
}

/// `key` as `sql` binds it. When it does not (a kind whose SQL is missing or does not hold the key), an error naming the key's kind
/// is logged and returned as an internal error (issue #1047): a server fault, never the caller's bad input, and the write or read
/// under that key is refused, never run with NULL or the key's text.
fn bound_by(sql: &dyn KeyKindSql, key: Key) -> ApiResult<Expr> {
    sql.bound(key).ok_or_else(|| {
        let kind = key.kind().id();
        tracing::error!(kind, "a key is not bound by the SQL of its kind");
        ApiError::internal(format!("a key of kind {kind} has no SQL to bind it"))
    })
}

/// `col IN (keys)` for a list of keys of one collection; an internal error when a key cannot be bound.
pub fn key_in(col: Expr, keys: &[Key]) -> ApiResult<Expr> {
    let values = keys
        .iter()
        .map(|k| key_value(*k))
        .collect::<ApiResult<Vec<_>>>()?;
    Ok(col.is_in(values))
}

/// `col = key`; an internal error when the key cannot be bound.
pub fn key_eq(col: Expr, key: Key) -> ApiResult<Expr> {
    Ok(col.eq(key_value(key)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    use sea_query::{PostgresQueryBuilder, Query};

    // Closest test: `key_kinds_tests.rs`, which reads each kind's SQL on its own; this reads the one entry point every query
    // binds a key through, for a key of each kind (issue #509).
    #[test]
    fn each_key_is_bound_as_its_kind_binds_it() {
        let sql = |k: Option<Key>| {
            k.and_then(|k| key_value(k).ok())
                .map(|e| Query::select().expr(e).to_string(PostgresQueryBuilder))
        };
        let u = "0190c0de-0000-7000-8000-000000000001";
        assert_eq!(sql(Key::read("7")).as_deref(), Some("SELECT 7"));
        assert_eq!(
            sql(Key::read(u)),
            Some(format!("SELECT CAST('{u}' AS uuid)"))
        );
        assert_eq!(sql(Key::read("sku-7")).as_deref(), Some("SELECT 'sku-7'"));
        // A key its kind's SQL does not bind is refused with an error naming the key's kind, never bound as NULL or as its
        // text (issue #1047): a link written under it fails, and a read under it fails, instead of storing NULL or finding nothing.
        let number = super::super::key_kinds::of(headla_core::model::key_kinds::number::kind());
        let uuid = Key::read(u).map(|k| bound_by(number, k));
        assert_eq!(
            uuid.map(|r| r.err()),
            Some(Some(ApiError::internal(
                "a key of kind uuid has no SQL to bind it"
            )))
        );
    }

    // Closest test: `each_key_is_bound_as_its_kind_binds_it` above. It cannot be extended: it binds through the shared registry,
    // where every kind has its SQL; this binds a UUID key, as a written link does, under a registry that lacks the UUID kind.
    #[test]
    fn a_link_under_a_kind_without_its_sql_is_refused() {
        use super::super::key_kinds::number;
        let kinds: Registry<dyn KeyKindSql> = Registry::new(vec![&number::ENTRY]);
        let key = Key::read("0190c0de-0000-7000-8000-000000000001");
        let bound = key.map(|k| key_value_in(&kinds, k));
        assert!(matches!(bound, Some(Err(ApiError::Internal(e))) if e.contains("uuid")));
    }
}
