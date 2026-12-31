//! A schema of its own for an integration test of the database crate.

use super::common::{config, schema_name};
use headla_db::Db;

/// Connect to a new schema named after `test`; None when the tests that need a database are skipped.
pub async fn schema(test: &str) -> Option<Db> {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return None;
    }
    let schema = schema_name(test);
    let connected = Db::connect(&config(&schema)).await;
    let (db, _, guard) = connected.expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    Some(db)
}
