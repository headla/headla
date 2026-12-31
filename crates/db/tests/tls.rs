//! TLS to PostgreSQL against a throw-away server with a self-signed certificate:
//! `sslmode=verify-full` with the CA file connects (also for the queue's pool),
//! a wrong or missing CA is refused, and `sslmode=disable` still works.

mod tls_server;

use headla_db::{Db, DbConfig, REQUEST_LIMIT};
use tls_server::TlsServer;

fn config(url: String, ca_file: Option<String>) -> DbConfig {
    DbConfig {
        database_url: url,
        pg_schema: Some(format!("tls_test_{}", std::process::id())),
        ca_file,
        request_limit: REQUEST_LIMIT,
    }
}

/// Is the connection of `pool` encrypted, as the server sees it?
async fn encrypted(pool: &sqlx::PgPool) -> bool {
    sqlx::query_scalar("SELECT ssl FROM pg_stat_ssl WHERE pid = pg_backend_pid()")
        .fetch_one(pool)
        .await
        .unwrap_or(false)
}

/// Connect with `url` and the CA file; the answer to "is it encrypted", or the error.
async fn connect(url: String, ca: Option<String>) -> Result<bool, String> {
    let (db, _, guard) = Db::connect(&config(url, ca))
        .await
        .map_err(|e| e.to_string())?;
    guard.release().await;
    let on = encrypted(&db.pool).await;
    // The queue library's pool is made from the same options: encrypted too.
    let queue_on = encrypted(&db.queue_pool()).await;
    assert_eq!(on, queue_on, "the queue pool uses the same TLS settings");
    // The schema is made in the database of the throw-away server; drop it as every test that names one does.
    db.drop_schema().await;
    db.pool.close().await;
    Ok(on)
}

#[tokio::test]
async fn verify_full_with_the_ca_file_connects_over_tls() {
    let Some(server) = TlsServer::start("full") else {
        return;
    };
    let ca = Some(server.ca_file());
    for host in ["localhost", "127.0.0.1"] {
        let url = server.url(host, "sslmode=verify-full");
        assert_eq!(connect(url, ca.clone()).await, Ok(true), "{host}");
    }
    // verify-ca and require work too.
    for mode in ["verify-ca", "require", "prefer"] {
        let url = server.url("localhost", &format!("sslmode={mode}"));
        assert_eq!(connect(url, ca.clone()).await, Ok(true), "{mode}");
    }
}

#[tokio::test]
async fn a_ca_file_alone_turns_on_full_verification() {
    let Some(server) = TlsServer::start("ca-only") else {
        return;
    };
    let url = server.url("localhost", "connect_timeout=5");
    assert_eq!(connect(url, Some(server.ca_file())).await, Ok(true));
}

#[tokio::test]
async fn an_unknown_ca_is_refused_with_verify_full_but_not_with_require() {
    let Some(server) = TlsServer::start("unknown-ca") else {
        return;
    };
    let strict = server.url("localhost", "sslmode=verify-full");
    let refused = connect(strict, None).await;
    assert!(
        refused.is_err(),
        "the self-signed certificate is not trusted: {refused:?}"
    );
    let encrypted_only = server.url("localhost", "sslmode=require");
    assert_eq!(connect(encrypted_only, None).await, Ok(true));
}

#[tokio::test]
async fn sslmode_disable_still_works_without_encryption() {
    let Some(server) = TlsServer::start("disable") else {
        return;
    };
    let plain = server.url("localhost", "sslmode=disable");
    assert_eq!(connect(plain, None).await, Ok(false));
}
