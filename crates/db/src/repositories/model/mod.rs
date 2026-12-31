//! The schema repository: collections and fields as real DDL plus their
//! system rows, in one transaction each, and rebuilding the RLS policies.

mod aliases;
mod collections;
mod columns;
pub(crate) mod cut_keys;
pub(crate) mod decimals;
mod fields;
mod forget;
pub(crate) mod full_text;
pub(crate) mod index_names;
mod indexes;
mod plan;
pub(crate) mod relations;
mod rename;
pub(crate) mod snapshot;

pub use indexes::create_sql as create_index_sql;
pub use plan::sql as plan_sql;
pub use snapshot::{PgSnapshotRepository, SnapshotRepository};

use crate::{commit, Db};
use async_trait::async_trait;
use headla_core::model::recipes::Plan;
use headla_core::model::rename::Change;
use headla_core::*;

#[async_trait]
pub trait SchemaRepository: Send + Sync {
    /// CREATE TABLE for `c` (its fields include the primary key).
    async fn create_collection(&self, c: &Collection, audit: Audit) -> ApiResult<()>;
    /// Store icon, colour, description, single-item flag and title field.
    async fn update_collection(&self, c: &Collection, audit: Audit) -> ApiResult<()>;
    /// DROP TABLE, with the grants on the collection and the fields elsewhere that read from it.
    async fn delete_collection(&self, name: &str, audit: Audit) -> ApiResult<()>;
    /// ADD COLUMN; `fill` sets the value in existing rows.
    async fn add_field(
        &self,
        coll: &str,
        f: &Field,
        fill: Option<&ColumnValue>,
        sort: i32,
        audit: Audit,
    ) -> ApiResult<()>;
    async fn update_field(&self, coll: &str, old: &Field, f: &Field, audit: Audit)
        -> ApiResult<()>;
    /// DROP COLUMN, and the field leaves the grants on its collection.
    async fn delete_field(&self, coll: &str, field: &str, audit: Audit) -> ApiResult<()>;
    /// Run the steps of a plan (a new collection, a new field) in one transaction: all of them or none.
    async fn apply_plan(&self, plan: &Plan, audit: Audit) -> ApiResult<()>;
    /// The targets that more than one item of `coll` links to through the many-to-one `field`: (target key, keys of the items).
    async fn duplicate_links(&self, coll: &str, field: &str) -> ApiResult<Vec<(Key, Vec<Key>)>>;
    /// Store the places of the collections (`sort` and folder, from the collections given) in one transaction.
    async fn order_collections(&self, changed: &[Collection], audit: Audit) -> ApiResult<()>;
    /// Put the fields of a collection in this order (every field once).
    async fn reorder_fields(&self, coll: &str, order: &[String], audit: Audit) -> ApiResult<()>;
    /// Rename a collection or a field in one transaction (table or column, every system row that names it, the policies of every
    /// table made again, the alias until `until`); a failure leaves everything as it was. `after` is the data model the caller expects:
    /// it says when the alias was made. The permissions are read again in the transaction, because they can change before its turn.
    async fn rename(
        &self,
        change: &Change,
        after: &Snapshot,
        until: Option<i64>,
        audit: Audit,
    ) -> ApiResult<()>;
    /// `CREATE INDEX` on several fields of `coll`, and its row, in one transaction.
    async fn add_index(&self, coll: &str, index: &Index, audit: Audit) -> ApiResult<()>;
    /// `DROP INDEX` for the index of `coll` called `name`, and its row.
    async fn drop_index(&self, coll: &str, name: &str, audit: Audit) -> ApiResult<()>;
    /// Rebuild every table's RLS policies; returns the row policies that were skipped.
    async fn sync_policies(&self) -> ApiResult<Vec<String>>;
}

#[derive(Debug)]
pub struct PgSchemaRepository {
    pub db: Db,
}

#[async_trait]
impl SchemaRepository for PgSchemaRepository {
    async fn create_collection(&self, c: &Collection, audit: Audit) -> ApiResult<()> {
        let mut tx = self.db.begin_model_change().await?;
        collections::create(&mut tx, c).await?;
        commit(tx, &audit).await
    }

    async fn update_collection(&self, c: &Collection, audit: Audit) -> ApiResult<()> {
        let mut tx = self.db.begin_model_change().await?;
        collections::update(&mut tx, c).await?;
        commit(tx, &audit).await
    }

    async fn delete_collection(&self, name: &str, audit: Audit) -> ApiResult<()> {
        let mut tx = self.db.begin_model_change().await?;
        collections::delete(&mut tx, name).await?;
        commit(tx, &audit).await
    }

    async fn add_field(
        &self,
        coll: &str,
        f: &Field,
        fill: Option<&ColumnValue>,
        sort: i32,
        audit: Audit,
    ) -> ApiResult<()> {
        let mut tx = self.db.begin_model_change().await?;
        fields::add(&mut tx, coll, f, fill, sort).await?;
        commit(tx, &audit).await
    }

    async fn update_field(
        &self,
        coll: &str,
        old: &Field,
        f: &Field,
        audit: Audit,
    ) -> ApiResult<()> {
        let mut tx = self.db.begin_model_change().await?;
        fields::update(&mut tx, coll, old, f).await?;
        commit(tx, &audit).await
    }

    async fn delete_field(&self, coll: &str, field: &str, audit: Audit) -> ApiResult<()> {
        let mut tx = self.db.begin_model_change().await?;
        fields::delete(&mut tx, coll, field).await?;
        commit(tx, &audit).await
    }

    async fn apply_plan(&self, plan: &Plan, audit: Audit) -> ApiResult<()> {
        let mut tx = self.db.begin_model_change().await?;
        plan::apply(&mut tx, plan).await?;
        commit(tx, &audit).await
    }

    async fn duplicate_links(&self, coll: &str, field: &str) -> ApiResult<Vec<(Key, Vec<Key>)>> {
        fields::duplicate_links(&self.db, coll, field).await
    }

    async fn order_collections(&self, changed: &[Collection], audit: Audit) -> ApiResult<()> {
        let mut tx = self.db.begin().await?;
        collections::place(&mut tx, changed).await?;
        commit(tx, &audit).await
    }

    async fn reorder_fields(&self, coll: &str, order: &[String], audit: Audit) -> ApiResult<()> {
        let mut tx = self.db.begin().await?;
        fields::reorder(&mut tx, coll, order).await?;
        commit(tx, &audit).await
    }

    async fn rename(
        &self,
        change: &Change,
        after: &Snapshot,
        until: Option<i64>,
        audit: Audit,
    ) -> ApiResult<()> {
        let mut tx = self.db.begin_model_change().await?;
        rename::run(&mut tx, change, after, until).await?;
        commit(tx, &audit).await
    }

    async fn add_index(&self, coll: &str, index: &Index, audit: Audit) -> ApiResult<()> {
        let mut tx = self.db.begin_model_change().await?;
        indexes::add(&mut tx, coll, index).await?;
        commit(tx, &audit).await
    }

    async fn drop_index(&self, coll: &str, name: &str, audit: Audit) -> ApiResult<()> {
        let mut tx = self.db.begin_model_change().await?;
        indexes::remove(&mut tx, coll, name).await?;
        commit(tx, &audit).await
    }

    async fn sync_policies(&self) -> ApiResult<Vec<String>> {
        self.db.sync_policies().await
    }
}
