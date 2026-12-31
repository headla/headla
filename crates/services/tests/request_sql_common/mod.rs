//! Shared by the tests of row-level security and of renames (issue #533): SQL run inside a caller's request transaction.

use headla_core::Caller;
use headla_testkit::Env;

/// A count by fixed SQL inside the caller's request transaction (rolled back).
pub async fn count_as(env: &Env, caller: &Caller, sql: &'static str) -> Result<i64, String> {
    let mut tx = env.db.request_tx(caller).await.map_err(|e| e.to_string())?;
    let n = sqlx::query_scalar::<sqlx::Postgres, i64>(sql)
        .fetch_one(&mut *tx)
        .await
        .map_err(|e| e.to_string());
    let _ = tx.rollback().await;
    n
}
