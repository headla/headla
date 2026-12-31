//! `count=matching`: the rows the filter and the search find, counted.

use crate::repositories::items::{count_on, select_count};
use async_trait::async_trait;
use headla_core::ApiResult;
use sea_query::Condition;
use sqlx::PgConnection;

headla_core::registry_entry! {
    /// The count.
    Matching: "matching", order 20
}

#[async_trait]
impl super::CountSql for Matching {
    async fn count(&self, conn: &mut PgConnection, coll: &str, cond: &Condition) -> ApiResult<i64> {
        count_on(conn, select_count(coll, cond.clone())).await
    }
}
