//! The SQL of the `m2m` relation kind: no constraint of its own (the junction collection has a foreign key to each
//! side) and a row in `headla_relations` that names the junction and its two fields.

use super::RelationSql;
use crate::{db_err, Tx};
use async_trait::async_trait;
use headla_core::{ApiResult, Field};

headla_core::registry_entry! {
    /// The many-to-many kind.
    ManyToMany: "m2m", order 30
}

#[async_trait]
impl RelationSql for ManyToMany {
    async fn record(&self, tx: &mut Tx, coll: &str, f: &Field) -> ApiResult<()> {
        let (Some(rel), Some(junction), Some(own), Some(other)) = (
            f.related_collection.as_ref(),
            f.junction_collection.as_ref(),
            f.junction_field.as_ref(),
            f.related_field.as_ref(),
        ) else {
            return Ok(());
        };
        sqlx::query(
            "INSERT INTO headla_relations
               (from_collection, from_field, to_collection, related_field, junction_collection, junction_field)
             VALUES ($1, $2, $3, $4, $5, $6)",
        )
        .bind(coll)
        .bind(&f.field)
        .bind(rel)
        .bind(other)
        .bind(junction)
        .bind(own)
        .execute(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))?;
        Ok(())
    }
}
