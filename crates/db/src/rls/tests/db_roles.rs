//! The role setup against a real database (issue #728): a missing request role is created again.

use super::{create_roles, ddl, REQUEST_ROLES};
use crate::shared::ROLE;
use crate::DbError;
use sqlx::{AssertSqlSafe, Connection, PgConnection};
use std::time::Duration;

async fn connect() -> PgConnection {
    let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| crate::DEFAULT_DATABASE_URL.into());
    PgConnection::connect(&url).await.unwrap()
}

async fn run(conn: &mut PgConnection, statement: String) {
    sqlx::raw_sql(AssertSqlSafe(statement))
        .execute(conn)
        .await
        .unwrap();
}

async fn create_role(conn: &mut PgConnection, role: &str) -> Result<bool, DbError> {
    ROLE.ensure(conn, role, ddl::create_role(role)).await
}

/// Wait until the connection `pid` waits for a lock that another one holds; false when it does not within ten seconds.
async fn is_held_up(conn: &mut PgConnection, pid: i32) -> bool {
    for _ in 0..200 {
        let held: bool = sqlx::query_scalar("SELECT cardinality(pg_blocking_pids($1)) > 0")
            .bind(pid)
            .fetch_one(&mut *conn)
            .await
            .unwrap();
        if held {
            return true;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
    false
}

/// Issue #728: the setup creates a request role that is missing. Closest test: `reset.rs`
/// `a_dropped_auth_function_is_back_after_the_next_start`, which cannot be extended: database roles belong to the
/// whole server, so removing one there would break every test that runs at the same time. Here the role is renamed
/// away inside a transaction that is rolled back, so other connections never see it missing.
#[tokio::test]
async fn a_missing_request_role_is_created_again() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let mut conn = connect().await;
    let mut tx = conn.begin().await.unwrap();
    let role = REQUEST_ROLES[0];
    let away = format!("{role}_away_{}", std::process::id());
    let rename = format!(
        "ALTER ROLE {} RENAME TO {}",
        ddl::ident(role),
        ddl::ident(&away)
    );
    run(&mut tx, rename).await;
    create_roles(&mut tx).await.unwrap();
    let exists: bool =
        sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_roles WHERE rolname = $1)")
            .bind(role)
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    tx.rollback().await.unwrap();
    assert!(exists, "{role} was not created again");
}

/// Issue #1104: roles belong to the whole server, so the start of a project in another database can make one between the look-up and the
/// `CREATE ROLE` of this start, which then goes on with that role. The closest test, `a_missing_request_role_is_created_again`, has one
/// connection and a role that nobody else makes. A role of its own name, because the request roles serve the tests beside this one.
#[tokio::test]
async fn a_role_that_another_start_makes_in_the_meantime_is_used() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let role = format!("headla_it_raced_{}", std::process::id());
    let (mut first, mut second) = (connect().await, connect().await);
    let pid: i32 = sqlx::query_scalar("SELECT pg_backend_pid()")
        .fetch_one(&mut second)
        .await
        .unwrap();
    let mut other = first.begin().await.unwrap();
    run(&mut other, ddl::create_role(&role)).await;
    // The second start cannot see the role yet; its own `CREATE ROLE` waits for the end of the first one's transaction.
    let name = role.clone();
    let start = tokio::spawn(async move { create_role(&mut second, &name).await });
    let raced = is_held_up(&mut other, pid).await;
    other.commit().await.unwrap();
    let ended = tokio::time::timeout(Duration::from_secs(10), start).await;
    run(&mut first, format!("DROP ROLE {}", ddl::ident(&role))).await;
    assert!(raced, "the second start did not wait for the first");
    let made = ended.unwrap().unwrap().unwrap();
    assert!(!made, "the first start made it");
}

/// The closest test is the one above, where the role is there after the failure; here it is not, so the start says what went wrong
/// (PostgreSQL keeps names that begin with `pg_` for itself).
#[tokio::test]
async fn a_role_that_cannot_be_made_stops_the_start_with_the_reason() {
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let refused = create_role(&mut connect().await, "pg_headla").await;
    let why = refused.unwrap_err().to_string();
    assert!(
        why.starts_with("could not create a database role") && why.contains("pg_headla"),
        "{why}"
    );
}
