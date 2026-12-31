//! Connecting: the schema, the pool, migrations, the project row and the setup lock.

use crate::error::sql;
use crate::{ddl, in_time, migrate, rls, Db, DbError, Pools, SIGN_IN_POOL_SIZE, VISITOR_POOL_SIZE};
use headla_core::*;
use sqlx::pool::PoolConnection;
use sqlx::postgres::{PgConnectOptions, PgPoolOptions};
use sqlx::{ConnectOptions, Connection, PgPool, Postgres};
use std::time::Duration;

/// Default connection string (overridden by DATABASE_URL).
pub const DEFAULT_DATABASE_URL: &str = "postgres://postgres@localhost:5432/headla";
/// Connections kept open to PostgreSQL for signed-in callers and Headla's own work; visitors have [`VISITOR_POOL_SIZE`]
/// more, and signing in [`SIGN_IN_POOL_SIZE`].
pub const POOL_SIZE: u32 = 8;
/// How long a request or a job waits for a free connection.
const LONGEST_WAIT: Duration = Duration::from_secs(5);
/// Advisory lock taken while one process sets up a project.
const SETUP_LOCK: i64 = 7212024;

/// Where to connect.
pub struct DbConfig {
    pub database_url: String,
    /// PostgreSQL schema to work in (None = the server default, normally `public`).
    pub pg_schema: Option<String>,
    /// A PEM file with the certificate authority to trust for TLS (`DATABASE_CA_FILE`),
    /// for servers whose certificate is not signed by a public one. With a CA file and no
    /// `sslmode` in the URL the connection is verified (`verify-full`).
    pub ca_file: Option<String>,
    /// How long PostgreSQL works on one statement of a request before it ends it (see [`crate::in_request`]).
    pub request_limit: Duration,
}

impl std::fmt::Debug for DbConfig {
    /// The password in the connection address is left out.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DbConfig")
            .field("database_url", &redact(&self.database_url))
            .field("pg_schema", &self.pg_schema)
            .field("ca_file", &self.ca_file)
            .field("request_limit", &self.request_limit)
            .finish()
    }
}

/// What a fresh connection found in `headla_settings`.
pub struct Project {
    pub secret: String,
    pub seeded: bool,
}

impl std::fmt::Debug for Project {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Project")
            .field("secret", &"[redacted]")
            .field("seeded", &self.seeded)
            .finish()
    }
}

/// Held while one process seeds and secures a project; release it when done.
#[derive(Debug)]
pub struct SetupGuard {
    conn: PoolConnection<Postgres>,
}

impl SetupGuard {
    pub async fn release(mut self) {
        let _ = sqlx::query("SELECT pg_advisory_unlock($1)")
            .bind(SETUP_LOCK)
            .execute(&mut *self.conn)
            .await;
    }
}

/// The connection options of `url` (which may carry `sslmode`), trusting
/// `ca_file` when it is given.
pub fn connect_options(url: &str, ca_file: Option<&str>) -> Result<PgConnectOptions, DbError> {
    let options: PgConnectOptions = url
        .parse()
        .map_err(|e: sqlx::Error| DbError::BadUrl(e.to_string()))?;
    let Some(ca) = ca_file.map(str::trim).filter(|f| !f.is_empty()) else {
        return Ok(options);
    };
    let options = options.ssl_root_cert(ca);
    Ok(if crate::address::sslmode(url).is_some() {
        options
    } else {
        options.ssl_mode(sqlx::postgres::PgSslMode::VerifyFull)
    })
}

pub(crate) fn connect_error(url: &str) -> impl FnOnce(sqlx::Error) -> DbError + '_ {
    move |source| DbError::Connect {
        url: redact(url),
        source,
    }
}

/// Create the schema if needed and return options that use it.
pub(crate) async fn schema_options(
    cfg: &DbConfig,
    base: PgConnectOptions,
) -> Result<PgConnectOptions, DbError> {
    let options = in_schema(cfg, base.clone())?;
    let Some(schema) = &cfg.pg_schema else {
        return Ok(options);
    };
    let mut conn = tokio::time::timeout(
        Duration::from_secs(5),
        sqlx::PgConnection::connect_with(&base),
    )
    .await
    .map_err(|_| DbError::Timeout)?
    .map_err(connect_error(&cfg.database_url))?;
    ddl::run(&mut conn, ddl::create_schema(schema))
        .await
        .map_err(sql("could not create the schema"))?;
    let _ = conn.close().await;
    Ok(options)
}

/// The options that use the schema of `cfg`, which may not be there: nothing is created.
pub(crate) fn in_schema(
    cfg: &DbConfig,
    base: PgConnectOptions,
) -> Result<PgConnectOptions, DbError> {
    let base = base.options([("TimeZone", "UTC".to_string())]);
    match &cfg.pg_schema {
        None => Ok(base),
        Some(schema) if valid_identifier(schema) => {
            Ok(base.options([("search_path", ddl::ident(schema))]))
        }
        Some(schema) => Err(DbError::BadSchema(schema.clone())),
    }
}

/// Take the setup lock, make sure the project row exists and read it.
async fn project_row(pool: &PgPool) -> Result<(Project, PoolConnection<Postgres>), DbError> {
    let mut lock = pool.acquire().await.map_err(sql("no connection"))?;
    sqlx::query("SELECT pg_advisory_lock($1)")
        .bind(SETUP_LOCK)
        .execute(&mut *lock)
        .await
        .map_err(sql("could not take the setup lock"))?;
    sqlx::query(
        "INSERT INTO headla_settings (id, secret) VALUES (1, $1) ON CONFLICT (id) DO NOTHING",
    )
    .bind(random_token())
    .execute(&mut *lock)
    .await
    .map_err(sql("could not create the project row"))?;
    let (secret, seeded): (String, bool) =
        sqlx::query_as("SELECT secret, seeded FROM headla_settings WHERE id = 1")
            .fetch_one(&mut *lock)
            .await
            .map_err(sql("could not read the project row"))?;
    Ok((Project { secret, seeded }, lock))
}

impl Db {
    /// Connect, create the schema if asked, run migrations, create the database roles
    /// and auth functions, keep the superuser flag to the built-in Administrator role, have
    /// every collection forget what is kept of an item that goes, make the columns of older
    /// decimal fields exact, give every index its own name and log the keys that PostgreSQL cut.
    /// Returns the guard that serialises project setup.
    pub async fn connect(cfg: &DbConfig) -> Result<(Db, Project, SetupGuard), DbError> {
        let base = connect_options(&cfg.database_url, cfg.ca_file.as_deref())?;
        let opts = schema_options(cfg, base).await?;
        let of = |size| {
            in_time(PgPoolOptions::new(), cfg.request_limit)
                .max_connections(size)
                .acquire_timeout(LONGEST_WAIT)
        };
        let visitors = of(VISITOR_POOL_SIZE).connect_lazy_with(opts.clone());
        let sign_in = of(SIGN_IN_POOL_SIZE).connect_lazy_with(opts.clone());
        let pool = of(POOL_SIZE)
            .connect_with(opts)
            .await
            .map_err(connect_error(&cfg.database_url))?;
        migrate::run(&pool).await?;
        let (project, mut lock) = project_row(&pool).await?;
        rls::setup(&mut lock).await?;
        crate::repositories::auth::only_administrator(&mut lock)
            .await
            .map_err(sql(
                "could not keep the superuser flag to the Administrator role",
            ))?;
        crate::repositories::items::revision_write::watch_items(&mut lock)
            .await
            .map_err(sql("could not make the triggers of the items that go"))?;
        let db = Db {
            pool: Pools {
                others: pool,
                visitors,
                sign_in,
            },
            pg_schema: cfg.pg_schema.clone(),
            rebuilds: rls::Rebuilds::default(),
            turns: rls::Turns::default(),
            request_limit: cfg.request_limit,
        };
        crate::repositories::model::decimals::make_exact(&db).await;
        crate::repositories::model::index_names::repair(&db).await;
        crate::repositories::model::cut_keys::tell(&db).await;
        Ok((db, project, SetupGuard { conn: lock }))
    }

    /// Start the job that gives every long text field without a full-text index one (a project of an older release, issue #29): it runs
    /// after the start, which never waits for it or fails with it, and builds each index without blocking the writes to its table. It ends
    /// with the number of indexes it made (none when another start of the project is building them).
    pub fn index_long_texts(&self) -> tokio::task::JoinHandle<usize> {
        let pool = self.pool.clone();
        tokio::spawn(
            async move { crate::repositories::model::full_text::index_missing(&pool).await },
        )
    }

    /// A pool for the job queue library, which keeps its tables in the shared
    /// `apalis` schema and needs the `hstore` type of `public`: its own search
    /// path, so it never sees (or is hidden by) the tables of this project's schema.
    ///
    /// A connection that is given back with something still to send is replaced by a new one, and the old one is dropped without a
    /// flush (issue #1684). The library drops a look at the queue when a worker stops, also in the middle of its `COMMIT`: PostgreSQL
    /// ends the transaction, and the connection would then send the `ROLLBACK` it queued for it, which the server answers with the
    /// warning "there is no transaction in progress". Closing the old connection would flush the `ROLLBACK` before its `Terminate`.
    pub fn queue_pool(&self) -> PgPool {
        let options = (*self.pool.connect_options())
            .clone()
            .options([("search_path", "apalis, public")]);
        let fresh = options.clone();
        PgPoolOptions::new()
            .max_connections(POOL_SIZE)
            .acquire_timeout(LONGEST_WAIT)
            .after_release(move |conn, _| {
                let fresh = fresh.clone();
                Box::pin(async move {
                    if conn.should_flush() {
                        *conn = fresh.connect().await?;
                    }
                    Ok(true)
                })
            })
            .connect_lazy_with(options)
    }

    /// Remove a check schema (never `public`) with its jobs, and close the pool.
    pub async fn drop_schema(&self) {
        if let Some(s) = self
            .pg_schema
            .as_deref()
            .filter(|s| *s != "public" && valid_identifier(s))
        {
            // The job queue table is shared by every schema: take this one's jobs with it.
            let _ = sqlx::query("DELETE FROM apalis.jobs WHERE job_type = $1")
                .bind(headla_core::queue_name(Some(s)))
                .execute(&self.pool)
                .await;
            let _ = ddl::run_on_pool(&self.pool, ddl::drop_schema(s)).await;
        }
        self.pool.close().await;
    }

    /// Whether PostgreSQL answers. Asked on the connections visitors cannot hold, whoever asks: a probe that finds them busy would restart a
    /// server that works.
    pub async fn ping(&self) -> bool {
        sqlx::query_scalar::<Postgres, i32>("SELECT 1")
            .fetch_one(&self.pool.others)
            .await
            .is_ok()
    }
}

/// Hide a password in a connection string before printing it.
pub fn redact(url: &str) -> String {
    match (url.find("://"), url.rfind('@')) {
        (Some(s), Some(at)) if at > s => match url[s + 3..at].split_once(':') {
            Some((user, _)) => format!("{}{}:***{}", &url[..s + 3], user, &url[at..]),
            None => url.to_string(),
        },
        _ => url.to_string(),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn passwords_are_hidden() {
        assert_eq!(
            super::redact("postgres://me:secret@db:5432/headla"),
            "postgres://me:***@db:5432/headla"
        );
        assert_eq!(
            super::redact("postgres://me@db/headla"),
            "postgres://me@db/headla"
        );
    }
}
