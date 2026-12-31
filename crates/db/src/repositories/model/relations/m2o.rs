//! The SQL of the `m2o` relation kind: a foreign key to the id of the target that sets the field to empty when the
//! target is deleted, and a row in `headla_relations`.

use super::{foreign_key, record_link, RelationSql};
use crate::Tx;
use async_trait::async_trait;
use headla_core::model::relations::DeleteRule;
use headla_core::{ApiResult, Field};
use sea_query::ForeignKeyCreateStatement;

headla_core::registry_entry! {
    /// The many-to-one kind.
    ManyToOne: "m2o", order 10
}

#[async_trait]
impl RelationSql for ManyToOne {
    /// `FOREIGN KEY (field) REFERENCES rel (id) ON DELETE SET NULL`.
    fn create_fk(&self, table: &str, f: &Field) -> Option<ForeignKeyCreateStatement> {
        foreign_key(table, f, DeleteRule::SetNull)
    }

    async fn record(&self, tx: &mut Tx, coll: &str, f: &Field) -> ApiResult<()> {
        record_link(tx, coll, f).await
    }
}
