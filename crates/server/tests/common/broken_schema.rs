//! A schema repository whose every call fails: a test double for a later step that can fail (the rebuild of the
//! database policies after a role change), so a test can show what is already saved when it does.

use async_trait::async_trait;
use headla_core::model::recipes::Plan;
use headla_core::model::rename::Change;
use headla_core::*;
use headla_db::SchemaRepository;

/// Every call answers with a server error; nothing is written.
#[derive(Debug)]
pub struct BrokenSchema;

fn broken<T>() -> ApiResult<T> {
    Err(ApiError::internal(
        "the policy rebuild failed (test double)",
    ))
}

#[async_trait]
impl SchemaRepository for BrokenSchema {
    async fn create_collection(&self, _: &Collection, _: Audit) -> ApiResult<()> {
        broken()
    }
    async fn update_collection(&self, _: &Collection, _: Audit) -> ApiResult<()> {
        broken()
    }
    async fn delete_collection(&self, _: &str, _: Audit) -> ApiResult<()> {
        broken()
    }
    async fn add_field(
        &self,
        _: &str,
        _: &Field,
        _: Option<&ColumnValue>,
        _: i32,
        _: Audit,
    ) -> ApiResult<()> {
        broken()
    }
    async fn update_field(&self, _: &str, _: &Field, _: &Field, _: Audit) -> ApiResult<()> {
        broken()
    }
    async fn delete_field(&self, _: &str, _: &str, _: Audit) -> ApiResult<()> {
        broken()
    }
    async fn apply_plan(&self, _: &Plan, _: Audit) -> ApiResult<()> {
        broken()
    }
    async fn duplicate_links(&self, _: &str, _: &str) -> ApiResult<Vec<(Key, Vec<Key>)>> {
        broken()
    }
    async fn order_collections(&self, _: &[Collection], _: Audit) -> ApiResult<()> {
        broken()
    }
    async fn reorder_fields(&self, _: &str, _: &[String], _: Audit) -> ApiResult<()> {
        broken()
    }
    async fn rename(&self, _: &Change, _: &Snapshot, _: Option<i64>, _: Audit) -> ApiResult<()> {
        broken()
    }
    async fn add_index(&self, _: &str, _: &Index, _: Audit) -> ApiResult<()> {
        broken()
    }
    async fn drop_index(&self, _: &str, _: &str, _: Audit) -> ApiResult<()> {
        broken()
    }
    async fn sync_policies(&self) -> ApiResult<Vec<String>> {
        broken()
    }
}
