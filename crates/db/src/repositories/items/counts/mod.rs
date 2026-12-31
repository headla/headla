//! The SQL of the counts of a list (`count=`): one module per count in this folder, each with `pub static ENTRY` of a type
//! that implements [`CountSql`]; the list is generated from the folder (`headla-registry-build`), so a new count is a new file
//! here (and one in `headla-core` that describes it) and edits no existing one. Each runs in the caller's request
//! transaction, so the row policies of the caller's role decide what is counted.

use async_trait::async_trait;
use headla_core::{ApiResult, Entry, Registry};
use sea_query::Condition;
use sqlx::PgConnection;
use std::sync::OnceLock;

/// A count of a list on the database side.
#[async_trait]
pub trait CountSql: Entry {
    /// The count of `coll` (alias `t0`), where `cond` is the list's filter and search.
    async fn count(&self, conn: &mut PgConnection, coll: &str, cond: &Condition) -> ApiResult<i64>;
}

include!(concat!(env!("OUT_DIR"), "/counts.rs"));

/// The built-in counts, as a registry of their own.
pub fn builtin() -> Registry<dyn CountSql> {
    Registry::new(entries())
}

/// The built-in counts as one shared value.
pub fn shared() -> &'static Registry<dyn CountSql> {
    static SHARED: OnceLock<Registry<dyn CountSql>> = OnceLock::new();
    SHARED.get_or_init(builtin)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Issue #525: the counts of the SQL side and of the description side (`headla-core`) are the same list, in one order.
    /// New test (not in `query/operators/registry_tests.rs`, the closest) because it holds another registry.
    #[test]
    fn every_count_has_its_sql_and_its_description() {
        let sql: Vec<&str> = shared().ids().collect();
        let described: Vec<&str> = headla_core::items::counts::shared().ids().collect();
        assert_eq!(sql, described);
        assert_eq!(sql, ["all", "matching", "estimate"]);
    }
}
