//! Fields with no column (one-to-many, many-to-many, the side of a one-to-one without the key) are the ones whose row in
//! `headla_relations` names a `related_field`. They depend on a collection or a field of another collection: the
//! back-pointing field, the junction and its two fields. When that is dropped the alias would show nothing and could
//! not be written, so it goes with it, out of the grants and the kept reasons too.

use super::forget;
use crate::{db_err, Tx};
use headla_core::ApiResult;

/// Drop the fields that read from `coll` (or, with `field`, from that field of it).
pub(crate) async fn drop_depending_on(
    tx: &mut Tx,
    coll: &str,
    field: Option<&str>,
) -> ApiResult<()> {
    let gone: Vec<(String, String)> = sqlx::query_as(
        "DELETE FROM headla_fields f USING headla_relations r
         WHERE r.from_collection = f.collection AND r.from_field = f.field AND r.related_field IS NOT NULL
           AND ((r.junction_collection IS NULL AND r.to_collection = $1 AND ($2::text IS NULL OR r.related_field = $2))
             OR (r.junction_collection IS NOT NULL
                 AND ((r.junction_collection = $1 AND ($2::text IS NULL OR r.junction_field = $2 OR r.related_field = $2))
                   OR ($2::text IS NULL AND r.to_collection = $1))))
         RETURNING f.collection, f.field",
    )
    .bind(coll)
    .bind(field)
    .fetch_all(&mut **tx)
    .await
    .map_err(|e| db_err(e, true))?;
    for (owner, alias) in gone {
        forget::field(tx, &owner, &alias).await?;
    }
    Ok(())
}
