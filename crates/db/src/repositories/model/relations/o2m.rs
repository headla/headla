//! The SQL of the `o2m` relation kind: no constraint of its own (the many-to-one on the other side has the foreign key)
//! and a row in `headla_relations` that says which field of the related collection points back.

use super::RelationSql;
use crate::{db_err, Tx};
use async_trait::async_trait;
use headla_core::{ApiResult, Field};

headla_core::registry_entry! {
    /// The one-to-many kind.
    OneToMany: "o2m", order 20
}

#[async_trait]
impl RelationSql for OneToMany {
    async fn record(&self, tx: &mut Tx, coll: &str, f: &Field) -> ApiResult<()> {
        let (Some(rel), Some(back)) = (f.related_collection.as_ref(), f.related_field.as_ref())
        else {
            return Ok(());
        };
        sqlx::query(
            "INSERT INTO headla_relations (from_collection, from_field, to_collection, related_field)
             VALUES ($1, $2, $3, $4)",
        )
        .bind(coll)
        .bind(&f.field)
        .bind(rel)
        .bind(back)
        .execute(&mut **tx)
        .await
        .map_err(|e| db_err(e, true))?;
        Ok(())
    }
}
