//! SchemaService indexes (issue #222): an index on several fields of a collection is made, previewed and dropped here. (An index on
//! one field is the `index` option of the field, changed with the field.) Each needs the privilege on `headla:schema` that the same
//! change of a field needs, is checked against the data model, and runs as DDL with its record in one transaction.

use super::SchemaService;
use crate::shared::crud::CrudService;
use headla_core::model::index::{check_new, find, index_name};
use headla_core::model::recipes::m2m::check_pair_stays;
use headla_core::*;

impl SchemaService {
    /// The index to make on `fields` of `coll`, after the checks.
    async fn checked_index(
        &self,
        coll: &str,
        fields: Vec<String>,
        acc: &Caller,
    ) -> ApiResult<Index> {
        let a = self.require(acc, "headla:schema", "insert").await?;
        let c = a.collection(coll).ok_or_else(ApiError::forbidden)?;
        check_new(c, &fields)?;
        Ok(Index {
            name: index_name(coll, &fields),
            fields,
            unique: false,
        })
    }

    /// The indexes on several fields of `coll` (needs `headla:schema` select).
    pub async fn indexes(&self, coll: &str, acc: &Caller) -> ApiResult<Vec<Index>> {
        let a = self.require(acc, "headla:schema", "select").await?;
        let c = a.collection(coll).ok_or_else(ApiError::forbidden)?;
        Ok(c.indexes.clone())
    }

    /// Make an index on several fields of `coll`; the index as stored.
    pub async fn create_index(
        &self,
        coll: &str,
        fields: Vec<String>,
        acc: &Caller,
    ) -> ApiResult<Index> {
        let index = self.checked_index(coll, fields, acc).await?;
        let audit = Audit::new(acc, "create", "indexes", format!("{coll}.{}", index.name));
        self.schema.add_index(coll, &index, audit).await?;
        self.written().await;
        Ok(index)
    }

    /// The SQL the index would run, with nothing run.
    pub async fn preview_index(
        &self,
        coll: &str,
        fields: Vec<String>,
        acc: &Caller,
    ) -> ApiResult<Vec<String>> {
        let index = self.checked_index(coll, fields, acc).await?;
        Ok(vec![headla_db::create_index_sql(
            coll,
            &index.name,
            &index.fields,
        )])
    }

    /// Drop the index of `coll` called `name`; the pair index of a junction stays while the junction has its `link_order`.
    pub async fn delete_index(&self, coll: &str, name: &str, acc: &Caller) -> ApiResult<()> {
        let a = self.require(acc, "headla:schema", "delete").await?;
        let c = a.collection(coll).ok_or_else(ApiError::forbidden)?;
        find(c, name)?;
        check_pair_stays(c, name)?;
        let audit = Audit::new(acc, "delete", "indexes", format!("{coll}.{name}"));
        self.schema.drop_index(coll, name, audit).await?;
        self.written().await;
        Ok(())
    }
}

#[cfg(test)]
#[path = "indexes_tests.rs"]
mod tests;
