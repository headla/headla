//! The SQL of the `o2o-inverse` relation kind: no constraint of its own (the `o2o` on the other side has the foreign key and
//! the `UNIQUE`) and a row in `headla_relations` that says which field of the related collection holds the key.

use super::{record_link, RelationSql};
use crate::Tx;
use async_trait::async_trait;
use headla_core::{ApiResult, Field};

headla_core::registry_entry! {
    /// The one-to-one kind (the side without the key).
    OneToOneInverse: "o2o-inverse", order 50
}

#[async_trait]
impl RelationSql for OneToOneInverse {
    async fn record(&self, tx: &mut Tx, coll: &str, f: &Field) -> ApiResult<()> {
        if f.related_field.is_none() {
            return Ok(());
        }
        record_link(tx, coll, f).await
    }
}
