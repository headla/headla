//! Helpers shared by the integration tests of the database crate that connect to PostgreSQL.

use headla_db::{Db, DbConfig, DEFAULT_DATABASE_URL, REQUEST_LIMIT};

/// The settings of a connection to `DATABASE_URL` (or the default) in the schema `schema`.
pub fn config(schema: &str) -> DbConfig {
    DbConfig {
        database_url: std::env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.into()),
        pg_schema: Some(schema.into()),
        ca_file: None,
        request_limit: REQUEST_LIMIT,
    }
}

/// The name of the schema that a test of this process has for itself: `name` tells the tests of one program apart.
#[allow(dead_code)] // Not every test program that has this module makes a schema this way.
pub fn schema_name(name: &str) -> String {
    format!("headla_it_{name}_{}", std::process::id())
}

/// A connection to a new schema of its own, named after `name` and this process, with the migrations run.
#[allow(dead_code)] // Not every test program that has this module makes a schema this way.
pub async fn fresh(name: &str) -> Db {
    let schema = schema_name(name);
    let (db, _, guard) = Db::connect(&config(&schema))
        .await
        .expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    db
}

/// The project of `db` in another process: its changes wait for the lock in the database, those of one process wait before it (issue #1680).
#[allow(dead_code)] // Not every test program that has this module needs a second process.
pub async fn another_process(db: &Db) -> Db {
    let schema = db.pg_schema.as_deref().expect("a schema of its own");
    let connected = Db::connect(&config(schema)).await;
    let (db, _, guard) = connected.expect("PostgreSQL (DATABASE_URL)");
    guard.release().await;
    db
}
