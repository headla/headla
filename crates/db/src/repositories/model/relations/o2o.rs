//! The SQL of the `o2o` relation kind: a foreign key to the id of the target with the `ON DELETE` rule the field chose
//! (the column itself is `UNIQUE`, and `NOT NULL` when the field is required), and a row in `headla_relations`.

use super::{foreign_key, record_link, RelationSql};
use crate::Tx;
use async_trait::async_trait;
use headla_core::model::relations::DeleteRule;
use headla_core::{ApiResult, Field};
use sea_query::ForeignKeyCreateStatement;

headla_core::registry_entry! {
    /// The one-to-one kind (the side with the key).
    OneToOne: "o2o", order 40
}

#[async_trait]
impl RelationSql for OneToOne {
    fn create_fk(&self, table: &str, f: &Field) -> Option<ForeignKeyCreateStatement> {
        foreign_key(table, f, DeleteRule::SetNull)
    }

    fn not_null(&self, f: &Field) -> bool {
        f.required
    }

    async fn record(&self, tx: &mut Tx, coll: &str, f: &Field) -> ApiResult<()> {
        record_link(tx, coll, f).await
    }
}
