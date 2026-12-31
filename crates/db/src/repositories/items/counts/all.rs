//! `count=all`: every row of the collection the caller's row policies let it read.

use crate::repositories::items::{count_on, select_count};
use async_trait::async_trait;
use headla_core::ApiResult;
use sea_query::Condition;
use sqlx::PgConnection;

headla_core::registry_entry! {
    /// The count.
    All: "all", order 10
}

#[async_trait]
impl super::CountSql for All {
    async fn count(&self, conn: &mut PgConnection, coll: &str, _: &Condition) -> ApiResult<i64> {
        count_on(conn, select_count(coll, Condition::all())).await
    }
}
