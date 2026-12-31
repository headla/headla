//! Environments created at the same moment all come up (#658). A new test file: the closest tests are
//! `crates/testkit/src/http_tests.rs` (it never opens a database) and the `with_env` tests of the other crates, which
//! each create one environment; only a test that creates several at once can meet the auth-function deadlock.

use headla_testkit::Env;
use sqlx::{Connection, PgConnection};

const AT_ONCE: usize = 8;
/// The Tests section of #728 asks for 20 clean runs in a row (#871).
const ROUNDS: usize = 20;

async fn connect() -> PgConnection {
    PgConnection::connect(&headla_testkit::database_url())
        .await
        .expect("PostgreSQL (DATABASE_URL)")
}

/// Clears the checksum comment of the shared `auth` schema, so every environment of the round writes the functions
/// again, the path that takes the locks (#728). Without it, only the first start on a fresh database writes them.
async fn clear_auth_comment() {
    let mut conn = connect().await;
    sqlx::raw_sql(
        "DO $$ BEGIN IF to_regnamespace('auth') IS NOT NULL THEN COMMENT ON SCHEMA auth IS NULL; END IF; END $$",
    )
    .execute(&mut conn)
    .await
    .expect("the comment of the auth schema is cleared");
    let _ = conn.close().await;
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
async fn environments_created_at_the_same_time_all_succeed() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    for round in 0..ROUNDS {
        clear_auth_comment().await;
        let tasks: Vec<_> = (0..AT_ONCE)
            .map(|_| tokio::spawn(Env::new(false)))
            .collect();
        let mut failures = Vec::new();
        for task in tasks {
            match task.await.expect("the task panicked") {
                Ok(env) => env.close().await,
                Err(e) => failures.push(e),
            }
        }
        assert!(failures.is_empty(), "round {round}: {failures:?}");
    }
}

/// An environment whose start fails removes its schema (#728). A new test: the closest test,
/// `environments_created_at_the_same_time_all_succeed` above, needs every start to succeed. The schema holds a
/// migrations record with the wrong columns, so the migrations fail after the schema exists.
#[tokio::test]
async fn a_start_that_fails_leaves_no_schema() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let schema = headla_testkit::unique_schema();
    let mut conn = connect().await;
    sqlx::raw_sql(sqlx::AssertSqlSafe(format!(
        "CREATE SCHEMA \"{schema}\"; CREATE TABLE \"{schema}\"._sqlx_migrations (wrong integer);"
    )))
    .execute(&mut conn)
    .await
    .expect("a schema with a broken migrations record");
    assert!(Env::in_schema(schema.clone(), false).await.is_err());
    let left: bool = sqlx::query_scalar("SELECT to_regnamespace($1) IS NOT NULL")
        .bind(&schema)
        .fetch_one(&mut conn)
        .await
        .expect("the schema is looked up");
    let _ = conn.close().await;
    assert!(!left, "the schema {schema} is left behind");
}
