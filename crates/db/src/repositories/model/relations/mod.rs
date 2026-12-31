//! The SQL of the relation kinds: one module per kind in this folder, each with `pub static ENTRY` of a type that
//! implements `RelationSql` (the foreign key and the row in `headla_relations`). The list is generated from the
//! folder (`headla-registry-build`); the description of each kind, with the keys of a batch of rows and how the
//! expanded targets are put back, is the module of the same name in `headla-core`. A kind never reads target rows:
//! the deep read (`headla-services` `items/read/expand.rs`) asks it for the keys, reads the targets like any other
//! items (the grants and the row-level security apply) and asks it to attach them.

use crate::Tx;
use async_trait::async_trait;
use headla_core::model::relations::DeleteRule;
use headla_core::{ApiResult, Entry, Field, Registry};
use sea_query::ForeignKeyCreateStatement;
use std::sync::OnceLock;

/// A relation kind on the database side.
#[async_trait]
pub trait RelationSql: Entry {
    /// The constraint that keeps the link in `CREATE TABLE` and `ADD COLUMN`: none unless the kind has one (a kind whose field
    /// has no column has none).
    fn create_fk(&self, _table: &str, _f: &Field) -> Option<ForeignKeyCreateStatement> {
        None
    }

    /// Must the column be `NOT NULL` (a one-to-one that is required)?
    fn not_null(&self, _f: &Field) -> bool {
        false
    }

    /// Record the relation of field `f` of `coll` in the system tables.
    async fn record(&self, tx: &mut Tx, coll: &str, f: &Field) -> ApiResult<()>;
}

include!(concat!(env!("OUT_DIR"), "/relations.rs"));

/// The built-in relation kinds, as a registry of their own.
pub fn builtin() -> Registry<dyn RelationSql> {
    Registry::new(entries())
}

/// The built-in relation kinds as one shared value.
pub fn shared() -> &'static Registry<dyn RelationSql> {
    static SHARED: OnceLock<Registry<dyn RelationSql>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

/// `FOREIGN KEY (field) REFERENCES related (id) ON DELETE rule`: the rule the field chose, else `default`.
pub(super) fn foreign_key(
    table: &str,
    f: &Field,
    default: DeleteRule,
) -> Option<ForeignKeyCreateStatement> {
    use sea_query::{Alias, ForeignKey, ForeignKeyAction};
    let rel = f.related_collection.as_ref()?;
    let action = match f.on_delete.unwrap_or(default) {
        DeleteRule::SetNull => ForeignKeyAction::SetNull,
        DeleteRule::Cascade => ForeignKeyAction::Cascade,
        DeleteRule::Restrict => ForeignKeyAction::Restrict,
    };
    Some(
        ForeignKey::create()
            .from(Alias::new(table), Alias::new(f.field.as_str()))
            .to(Alias::new(rel.as_str()), Alias::new("id"))
            .on_delete(action)
            .to_owned(),
    )
}

/// The row of a link in `headla_relations` (the kinds fill in what they need).
pub(super) async fn record_link(tx: &mut Tx, coll: &str, f: &Field) -> ApiResult<()> {
    let Some(rel) = f.related_collection.as_ref() else {
        return Ok(());
    };
    sqlx::query(
        "INSERT INTO headla_relations (from_collection, from_field, to_collection, on_delete, related_field)
         VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(coll)
    .bind(&f.field)
    .bind(rel)
    .bind(f.on_delete.unwrap_or(DeleteRule::SetNull).sql())
    .bind(f.related_field.as_deref())
    .execute(&mut **tx)
    .await
    .map_err(|e| crate::db_err(e, true))?;
    Ok(())
}

/// The SQL of the kind of relation a field is, when it is one.
pub fn of(f: &Field) -> Option<&'static dyn RelationSql> {
    if f.field_type.is_relation() {
        shared().get(f.field_type.spec().id())
    } else {
        None
    }
}

#[cfg(test)]
#[path = "relations_tests.rs"]
mod tests;
