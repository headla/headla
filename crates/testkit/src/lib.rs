//! Integration-test support: every test gets its own throwaway PostgreSQL
//! schema and Redis key prefix (from `DATABASE_URL` / `REDIS_URL`), optionally
//! with the demo content, and both are removed afterwards, even when the test fails.

pub mod cache_prefix;
mod changes;
mod drafts;
pub mod dump;
mod failing_reads;
pub mod failing_snapshot;
pub mod held_cache;
pub mod hostile_html;
pub mod http;
pub mod memory;
pub mod model;
pub mod pictures;
pub mod provider;
pub mod provider_server;
mod public_grants;
pub mod range_service;
pub mod receiver;
mod role_addresses;
pub mod router_list;
pub mod s3_server;
mod short_limit;
mod starts;
mod taken_connections;
pub mod wait;
mod webhook_workers;
pub mod webp_stream;

pub use dump::{drop_schema, load_dump, RELEASE_SCHEMA};
pub use failing_reads::MembershipReads;
use futures::FutureExt;
use headla_cache::{Cache, DEFAULT_REDIS_URL};
use headla_core::{queue_name, Caller};
use headla_db::{Db, Repositories, DEFAULT_DATABASE_URL};
use headla_jobs::{start, Backoff, Queue, Registry, Relay, Rules, RunConfig, Workers};
use headla_mail::{JobOutbox, Mailer, Mode};
use headla_services::Services;
use std::future::Future;
use std::panic::AssertUnwindSafe;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::time::Duration;

/// The demo logins of a test project. A real demo makes random passwords; tests need to know
/// theirs, so they seed these (only in test projects, never as the demo of a real install).
pub const ADMIN_PW: &str = "fixture-key-alpha-7391";
pub const EDITOR_PW: &str = "fixture-key-bravo-4826";
pub const AUTHOR_PW: &str = "fixture-key-charlie-5503";

/// [`ADMIN_PW`], [`EDITOR_PW`] and [`AUTHOR_PW`] as the passwords to seed.
pub fn demo_passwords() -> headla_core::DemoPasswords {
    headla_core::DemoPasswords([ADMIN_PW.into(), EDITOR_PW.into(), AUTHOR_PW.into()])
}

pub const SECRET: &[u8] = b"integration-test-signing-key-0123456789";

/// The address links in test emails point to.
pub const PUBLIC_URL: &str = "http://127.0.0.1:8800";

static NEXT: AtomicU32 = AtomicU32::new(0);

/// The queue, the log mailer and its folder for a test schema.
fn mail_parts(db: &Db, repos: &Repositories, schema: &str) -> (Queue, Arc<Mailer>, PathBuf) {
    let source = headla_services::mail_settings_source(repos.settings.clone());
    let dir = mail_dir_of(schema);
    let mailer = Arc::new(
        Mailer::new(Mode::Log(dir.clone()), SECRET, None, source)
            .with_processed(repos.processed.clone()),
    );
    (
        Queue::new(db.queue_pool(), queue_name(Some(schema))),
        mailer,
        dir,
    )
}

/// A database schema, a cache prefix, and the services on top of them.
pub struct Env {
    pub db: Db,
    pub repos: Repositories,
    pub cache: Arc<Cache>,
    pub services: Services,
    pub schema: String,
    /// This schema's job queue (messages are queued here, never sent in a request).
    pub queue: Queue,
    /// Delivers `mail.send` jobs with the log transport, into `mail_dir`.
    pub mailer: Arc<Mailer>,
    pub mail_dir: PathBuf,
}

impl std::fmt::Debug for Env {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Env").finish_non_exhaustive()
    }
}

/// Where the log transport of a test writes.
fn mail_dir_of(schema: &str) -> PathBuf {
    std::env::temp_dir().join(format!("headla-it-mail-{schema}"))
}

pub fn database_url() -> String {
    std::env::var("DATABASE_URL").unwrap_or_else(|_| DEFAULT_DATABASE_URL.into())
}

pub fn redis_url() -> String {
    std::env::var("REDIS_URL").unwrap_or_else(|_| DEFAULT_REDIS_URL.into())
}

/// A schema name no other test uses: `headla_it_<pid>_<n>`.
pub fn unique_schema() -> String {
    let n = NEXT.fetch_add(1, Ordering::SeqCst);
    format!("headla_it_{}_{n}", std::process::id())
}

/// Add the demo content (with the test passwords) when asked, and build the row policies.
async fn prepare(services: &Services, seed: bool) -> Result<(), String> {
    if seed {
        let passwords = demo_passwords();
        let seeded = services.seed(&passwords, &|| {}).await;
        seeded.map_err(|e| e.to_string())?;
    }
    services
        .sync_policies()
        .await
        .map(|_| ())
        .map_err(|e| e.to_string())
}

impl Env {
    /// The environment of a release that was dumped: its schema loaded, then this build's migrations run on it, and no demo
    /// content added (the dump has it).
    pub async fn restored(dump: &str) -> Result<Env, String> {
        let schema = load_dump(dump).await?;
        Env::in_schema(schema, false).await
    }

    /// Connect to a new schema, run the migrations and, when `seed`, add the demo content.
    pub async fn new(seed: bool) -> Result<Env, String> {
        Env::in_schema(unique_schema(), seed).await
    }

    /// Connect to `schema` (made when it is not there), run the migrations it still needs and, when `seed`, add the demo content.
    pub async fn in_schema(schema: String, seed: bool) -> Result<Env, String> {
        let cfg = dump::env_config(&schema);
        let (db, guard, schema_guard) = dump::connect_or_drop(&cfg).await?;
        let repos = Repositories::postgres(&db);
        let cache = Cache::new(&redis_url(), &format!("headla:it:{schema}:"));
        let cache = Arc::new(cache.patient());
        let (queue, mailer, mail_dir) = mail_parts(&db, &repos, &schema);
        let outbox = Arc::new(JobOutbox::new(repos.outbox.clone(), mailer.clone()));
        let services = Services::new(
            repos.clone(),
            cache.clone(),
            SECRET.to_vec(),
            outbox,
            PUBLIC_URL.into(),
        );
        let result = prepare(&services, seed).await;
        guard.release().await;
        let env = Env {
            db,
            repos,
            cache,
            services,
            schema,
            queue,
            mailer,
            mail_dir,
        };
        schema_guard.disarm();
        if let Err(e) = result {
            env.close().await;
            return Err(e);
        }
        Ok(env)
    }

    /// The same database with a cache that can't reach Redis.
    pub fn offline_services(&self) -> Services {
        self.offline_services_at(PUBLIC_URL)
    }

    /// The same, for a project served at `public_url` (for example an `https://` address).
    pub fn offline_services_at(&self, public_url: &str) -> Services {
        self.offline_services_with(
            public_url,
            Arc::new(headla_services::auth::breach::NoSource),
        )
    }

    /// The same, with a source for the optional breached-password check.
    pub fn offline_services_with(
        &self,
        public_url: &str,
        breach: Arc<dyn headla_services::auth::breach::RangeSource>,
    ) -> Services {
        self.offline_services_over(self.repos.clone(), public_url, breach)
    }

    /// Workers that deliver the queued messages (log transport), with short waits.
    pub fn mail_workers(&self) -> Workers {
        let cfg = RunConfig {
            concurrency: 2,
            backoff: Backoff {
                base: Duration::from_millis(30),
                max: Duration::from_millis(200),
            },
            poll: Duration::from_millis(50),
            grace: Duration::from_secs(5),
        };
        let registry = self.mailer.register(Registry::new());
        let mut workers = start(&self.queue, Arc::new(registry), vec![], &cfg);
        workers.relay(self.relay(), cfg.poll);
        workers
    }

    /// The relay that moves this schema's outbox rows to its queue (it has no event rules).
    pub fn relay(&self) -> Relay {
        Relay::new(self.repos.outbox.clone(), Rules::new())
    }

    /// The messages the log transport wrote so far, oldest first: (file text).
    pub fn mails(&self) -> Vec<String> {
        let mut files: Vec<PathBuf> = std::fs::read_dir(&self.mail_dir)
            .map(|d| d.flatten().map(|e| e.path()).collect())
            .unwrap_or_default();
        files.retain(|p| p.extension().is_some_and(|e| e == "txt"));
        files.sort();
        files
            .iter()
            .filter_map(|p| std::fs::read_to_string(p).ok())
            .collect()
    }

    /// The `mail.send` jobs queued so far: (status, recipient, template). Messages still in the
    /// outbox are moved to the queue first, as the relay of a running server does within a second.
    /// A running server also queues jobs of its own in this queue (one every minute); they are left out.
    pub async fn queued_mail(&self) -> Vec<(String, String, String)> {
        let _ = self.relay().flush().await;
        sqlx::query_as(
            "WITH mine AS MATERIALIZED (
                SELECT id, status, convert_from(job, 'UTF8')::jsonb AS job FROM apalis.jobs WHERE job_type = $1)
             SELECT status, job #>> '{payload,to}', job #>> '{payload,template}'
             FROM mine WHERE job ->> 'name' = 'mail.send' ORDER BY id",
        )
        .bind(self.queue.name())
        .fetch_all(&self.db.pool)
        .await
        .unwrap_or_default()
    }

    /// The signed-in caller for a demo login.
    pub async fn caller(&self, email: &str, password: &str) -> Result<Caller, String> {
        let t = self
            .services
            .auth
            .login(email, password, headla_services::Origin::default())
            .await
            .map_err(|e| e.to_string())?;
        self.services
            .auth
            .authenticate(Some(&t.access_token), None)
            .await
            .map_err(|e| e.to_string())
    }

    /// Remove the schema and the cache keys.
    pub async fn close(&self) {
        let _ = std::fs::remove_dir_all(&self.mail_dir);
        self.cache.clear_prefix().await;
        self.db.drop_schema().await;
    }
}

/// Run `body` in a fresh environment and clean up afterwards, also when it panics.
/// With `HEADLA_SKIP_INTEGRATION=1` the test is skipped (no database needed).
pub async fn with_env<F, Fut>(seed: bool, body: F)
where
    F: FnOnce(Arc<Env>) -> Fut,
    Fut: Future<Output = ()>,
{
    if std::env::var("HEADLA_SKIP_INTEGRATION").as_deref() == Ok("1") {
        return;
    }
    let env = match Env::new(seed).await {
        Ok(e) => Arc::new(e),
        Err(e) => panic!("integration test environment: {e}"),
    };
    let outcome = AssertUnwindSafe(body(env.clone())).catch_unwind().await;
    env.close().await;
    if let Err(p) = outcome {
        std::panic::resume_unwind(p);
    }
}
