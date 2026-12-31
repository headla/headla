//! Dumps of a release (issue #241): load the dump of the project of a release (`release/fixture.sql`) into a schema of its own, and
//! remove a schema again, also the one of a start that failed.

/// The name of the schema in a dump of a release (`release/fixture.sql`): a test replaces it with a schema of its own.
pub const RELEASE_SCHEMA: &str = "headla_release_fixture";

/// Load a dump of a release into a schema of its own (the name of [`RELEASE_SCHEMA`] in the text is replaced), without
/// running any migration of this build. Returns the schema; remove it with [`drop_schema`].
pub async fn load_dump(dump: &str) -> Result<String, String> {
    use sqlx::Connection;
    let schema = super::unique_schema();
    // The dump creates policies that name the shared `auth` functions: it takes their lock shared, as a policy rebuild does,
    // so a project that starts meanwhile never deadlocks with it (the script runs as one transaction, issue #571).
    let lock = headla_db::rls::SHARE_AUTH_FUNCTIONS;
    let text = format!("{lock};\n{}", dump.replace(RELEASE_SCHEMA, &schema));
    let mut conn = sqlx::PgConnection::connect(&super::database_url())
        .await
        .map_err(|e| {
            format!("{e}. Start PostgreSQL (dev-services/start.sh) or set DATABASE_URL.")
        })?;
    let loaded = sqlx::raw_sql(sqlx::AssertSqlSafe(text))
        .execute(&mut conn)
        .await;
    let _ = conn.close().await;
    match loaded {
        Ok(_) => Ok(schema),
        Err(e) => {
            drop_schema(&schema).await;
            Err(format!("the dump could not be loaded: {e}"))
        }
    }
}

/// Removes its schema when dropped, also while a panic unwinds, unless [`SchemaGuard::disarm`] was called. It covers the
/// steps between the start and the finished environment, which own nothing else that removes the schema (#871).
pub(crate) struct SchemaGuard(Option<String>);

impl SchemaGuard {
    /// The environment now owns the schema: dropping the guard leaves it.
    pub(crate) fn disarm(mut self) {
        self.0 = None;
    }
}

impl Drop for SchemaGuard {
    /// `Drop` cannot await, so the schema is removed on a thread of its own with a small runtime, and the drop waits
    /// for it: the schema is gone when the guard is.
    fn drop(&mut self) {
        let Some(schema) = self.0.take() else { return };
        let cleanup = std::thread::spawn(move || {
            if let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                runtime.block_on(drop_schema(&schema));
            }
        });
        let _ = cleanup.join();
    }
}

/// The start options of the test environment in `schema`. Its sessions carry the schema's name as their application
/// name, so [`drop_schema`] can end the ones a panic left open (#871). The start refuses a schema name that is not a
/// plain identifier, so the name needs no escaping in the address.
pub(crate) fn env_config(schema: &str) -> headla_db::DbConfig {
    let url = super::database_url();
    let join = if url.contains('?') { '&' } else { '?' };
    headla_db::DbConfig {
        database_url: format!("{url}{join}application_name={schema}"),
        pg_schema: Some(schema.to_string()),
        ca_file: std::env::var("DATABASE_CA_FILE").ok(),
        request_limit: headla_db::REQUEST_LIMIT,
    }
}

/// Start the project in `cfg`'s schema; when the start fails, remove the schema it may have made, so no test leaves
/// one behind (#728). On success the schema is held by the returned guard until the caller disarms it (#871).
pub(crate) async fn connect_or_drop(
    cfg: &headla_db::DbConfig,
) -> Result<(headla_db::Db, headla_db::SetupGuard, SchemaGuard), String> {
    match headla_db::Db::connect(cfg).await {
        // The tests work on a pool that notes the backends of the changes under test (issue #846); the first pool
        // goes when the setup guard gives its connection back.
        Ok((db, _project, guard)) => {
            let pool = headla_db::Pools {
                others: crate::changes::noting(&db.pool.others),
                visitors: crate::changes::noting(&db.pool.visitors),
                sign_in: crate::changes::noting(&db.pool.sign_in),
            };
            let db = headla_db::Db { pool, ..db };
            Ok((db, guard, SchemaGuard(cfg.pg_schema.clone())))
        }
        Err(e) => {
            if let Some(schema) = &cfg.pg_schema {
                drop_schema(schema).await;
            }
            Err(format!(
                "{e}. Start PostgreSQL (dev-services/start.sh) or set DATABASE_URL."
            ))
        }
    }
}

/// Remove a schema and everything in it.
///
/// A panic in the start of an environment unwinds on a runtime that then blocks in [`SchemaGuard`]'s drop, so the
/// environment's own sessions never roll back or close, and keep their locks (also the setup lock). Those sessions are
/// named after the schema ([`env_config`]): they are ended first. Any other lock is waited for at most `lock_timeout`,
/// so the removal never hangs (#871).
pub async fn drop_schema(schema: &str) {
    use sqlx::Connection;
    if let Ok(mut conn) = sqlx::PgConnection::connect(&super::database_url()).await {
        let _ = sqlx::query(
            "SELECT pg_terminate_backend(pid) FROM pg_stat_activity \
             WHERE datname = current_database() AND application_name = $1 AND pid <> pg_backend_pid()",
        )
        .bind(schema)
        .execute(&mut conn)
        .await;
        let _ = sqlx::query("SET lock_timeout = '30s'")
            .execute(&mut conn)
            .await;
        let _ = sqlx::query(sqlx::AssertSqlSafe(format!(
            "DROP SCHEMA IF EXISTS \"{schema}\" CASCADE"
        )))
        .execute(&mut conn)
        .await;
        let _ = conn.close().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A new empty schema.
    async fn make() -> String {
        use sqlx::Connection;
        let schema = crate::unique_schema();
        let mut conn = sqlx::PgConnection::connect(&crate::database_url())
            .await
            .unwrap();
        sqlx::query(sqlx::AssertSqlSafe(format!("CREATE SCHEMA \"{schema}\"")))
            .execute(&mut conn)
            .await
            .unwrap();
        let _ = conn.close().await;
        schema
    }

    async fn exists(schema: &str) -> bool {
        use sqlx::Connection;
        let mut conn = sqlx::PgConnection::connect(&crate::database_url())
            .await
            .unwrap();
        let found = sqlx::query_scalar("SELECT to_regnamespace($1) IS NOT NULL")
            .bind(schema)
            .fetch_one(&mut conn)
            .await
            .unwrap();
        let _ = conn.close().await;
        found
    }

    /// Issue #871: a panic after the start, before the environment is built, removes the schema. Closest test:
    /// `a_start_that_fails_leaves_no_schema` in `tests/concurrent_envs.rs`, which cannot be extended: it reaches the
    /// failure through `Env::in_schema`, and no input makes that panic between the start and the environment.
    #[tokio::test]
    async fn a_panic_before_the_environment_is_built_leaves_no_schema() {
        if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
            return;
        }
        let schema = make().await;
        let guard = SchemaGuard(Some(schema.clone()));
        let panicked = tokio::spawn(async move {
            let _guard = guard;
            panic!("a panic between the start and the environment");
        })
        .await;
        assert!(panicked.is_err());
        assert!(!exists(&schema).await, "the schema {schema} is left behind");
        let kept = make().await;
        SchemaGuard(Some(kept.clone())).disarm();
        assert!(exists(&kept).await, "a disarmed guard removed {kept}");
        drop_schema(&kept).await;
        a_panic_inside_a_transaction_of_the_start_neither_hangs_nor_leaves_a_lock().await;
    }

    /// Start in `cfg`'s schema as `Env::in_schema` does (same bindings, so the same drop order), take a lock in the
    /// schema inside a transaction, as `prepare` does while it seeds, and panic there.
    async fn start_then_panic_in_a_transaction(cfg: headla_db::DbConfig) {
        let (db, _setup, _schema) = connect_or_drop(&cfg).await.unwrap();
        let schema = cfg.pg_schema.clone().unwrap();
        let mut tx = db.pool.begin().await.unwrap();
        sqlx::query(sqlx::AssertSqlSafe(format!(
            "CREATE TABLE \"{schema}\".held (id int)"
        )))
        .execute(&mut *tx)
        .await
        .unwrap();
        panic!("a panic inside a transaction of the start");
    }

    /// Review of #871: the panic unwinds on a runtime that is now blocked, so the transaction's rollback and the start's
    /// connections stay open with their locks. The clean-up still finishes, removes the schema and frees the setup lock.
    async fn a_panic_inside_a_transaction_of_the_start_neither_hangs_nor_leaves_a_lock() {
        use std::time::Duration;
        let schema = crate::unique_schema();
        let cfg = env_config(&schema);
        let (done, finished) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
                .unwrap();
            let unwound = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                runtime.block_on(start_then_panic_in_a_transaction(cfg))
            }));
            let _ = done.send(unwound.is_err());
        });
        let unwound = finished.recv_timeout(Duration::from_secs(90));
        assert_eq!(unwound, Ok(true), "the clean-up after the panic hung");
        assert!(!exists(&schema).await, "the schema {schema} is left behind");
        let next = tokio::time::timeout(Duration::from_secs(60), crate::Env::new(false)).await;
        let env = next.expect("the setup lock is still held").unwrap();
        env.close().await;
    }
}
