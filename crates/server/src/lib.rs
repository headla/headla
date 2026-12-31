//! The Headla server: configuration and wiring. Repositories, services and controllers are put together here, with the embedded web admin.
#![warn(clippy::print_stdout, clippy::print_stderr)] // `output` says why

pub mod config;
pub mod connections;
pub mod demo;
mod discard;
mod edge;
pub mod export;
mod files;
pub mod jobs;
pub mod logging;
mod mail;
pub mod output;
pub mod panics;
mod plan;
pub mod project;
pub mod pwned;
mod query_limit;
pub mod rotate;
pub mod secret;
pub mod security;
mod service;
pub mod stop;
pub mod tls;
pub mod web;

pub use config::{Config, DEFAULT_PORT};
pub use plan::database;
pub use service::{app, app_with, service, service_with, AppService};

/// The crates below the server that the self-test runner (`headla-check`, which depends on the server only) uses,
/// named through the server.
pub mod libs {
    pub use headla_cache as cache;
    pub use headla_core as core;
    pub use headla_db as db;
    pub use headla_jobs as jobs;
    pub use headla_mail as mail;
    pub use headla_net as net;
    pub use headla_services as services;
}

use headla_api::Edge;
use headla_cache::Cache;
use headla_db::{redact, Db, DbError, Project, Repositories, SetupGuard};
use headla_services::Services;
use output::warn;
use plan::{plan, Plan};
use std::sync::Arc;

/// Starting the server failed.
#[derive(Debug, thiserror::Error)]
pub enum StartError {
    #[error(transparent)]
    Db(#[from] DbError),
    /// A step of the seeding failed, which leaves the project half-made.
    #[error("seeding demo content failed: {0}\n{over}", over = demo::START_OVER)]
    Seed(String),
    /// An earlier `--demo` start ended after it saved the demo accounts and before the project was finished (issue #1719).
    #[error("--demo cannot go on: this project already has an administrator, but its demo content was not finished (an earlier start was stopped half-way). Its demo passwords cannot be shown again.\n{over}", over = demo::START_OVER)]
    HalfDemo,
    #[error("could not set up row-level security: {0}")]
    Policies(String),
    #[error("{0}")]
    Secret(String),
    /// `HEADLA_DEMO_PASSWORD` does not pass the password policy.
    #[error("{0}")]
    DemoPassword(String),
    /// A setting of the edge (`HEADLA_TRUSTED_PROXIES`, `HEADLA_PROXY_HEADER`, `HEADLA_ALLOWED_ORIGINS`, `HEADLA_RATE_LIMIT…`,
    /// `HEADLA_MAX_LIMIT`, `HEADLA_PUBLIC_URL`, `HEADLA_PWNED_URL`, `HEADLA_OUTBOUND_HOSTS`) cannot be read.
    #[error("{0}")]
    Edge(String),
    /// `HEADLA_QUERY_SECONDS` cannot be read.
    #[error("{0}")]
    QueryLimit(String),
    /// A connection to another machine would go without encryption and nobody allowed it.
    #[error("{0}")]
    Plaintext(String),
    /// `HEADLA_FILES_MAX_BYTES` or `HEADLA_FILES_TYPES` cannot be read, the storage driver cannot be built, or the place holds the files of another project.
    #[error("{0}")]
    Files(String),
    /// A repair of stored rows made at the start (for projects made before a rule) failed.
    #[error("{0}")]
    Repair(String),
}

/// A connected server: database, repositories and services.
pub struct Started {
    pub db: Db,
    pub repos: Repositories,
    pub services: Arc<Services>,
    /// Delivers the `mail.send` jobs (SMTP, or the log transport in development).
    pub mailer: Arc<headla_mail::Mailer>,
    /// The trusted proxies, rate limits and allowed websites the web server runs with.
    pub edge: Edge,
    /// The keys that seal and open: the current secret and the ones it replaced.
    pub keys: headla_secrets::Keyring,
    /// The sinks of the log export, read once: a secret file that goes away later does not switch a sink off.
    pub log_export: export::Settings,
    /// The passwords of the demo accounts when this start added the demo content (else None);
    /// shown once ([`start_showing`], or the caller of [`start`]) and kept nowhere else.
    pub demo: Option<headla_core::DemoPasswords>,
}

impl std::fmt::Debug for Started {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Started").finish_non_exhaustive()
    }
}

/// Set up the collection of files, repair the search switches and rebuild the row-level security policies.
async fn prepare(services: &Services) -> Result<(), StartError> {
    services
        .files
        .ensure()
        .await
        .map_err(|e| StartError::Files(format!("could not set up the collection of files: {e}")))?;
    // A project made before hiding a field switched its search off still searches the hidden fields Headla fills in, and one made before
    // issue #1008 may keep the "Search by words" switch and its index on a long text that is not searched or is hidden.
    services.schema.repair_search().await.map_err(|e| {
        StartError::Repair(format!(
            "could not repair the search switches of the fields: {e}"
        ))
    })?;
    let skipped = services
        .sync_policies()
        .await
        .map_err(|e| StartError::Policies(e.to_string()))?;
    skipped
        .iter()
        .for_each(|p| warn(format_args!("row policy skipped: {p}")));
    Ok(())
}

/// Connect to the database and run the migrations.
async fn connect(plan: &Plan) -> Result<(Db, Project, SetupGuard), StartError> {
    let connected = Db::connect(&plan.database)
        .await
        .inspect_err(|e| security::connect_failed("postgres", &e.to_string()))?;
    // Before anything else can fail: a start that ends early has said it too (issue #1722).
    security::database_account(&connected.0.account().await?);
    Ok(connected)
}

/// Connect, migrate, add demo content when `cfg.demo` asks for it and the project is still empty, and rebuild the row-level security policies.
pub async fn start(cfg: &Config) -> Result<Started, StartError> {
    start_showing(cfg, &stop::Whole::default(), |_| {}).await
}

/// [`start`], which gives the demo passwords to `show` as soon as the administrator among them is saved. Adding the demo
/// content is work in `whole`, for [`stop::unless_asked`].
pub async fn start_showing(
    cfg: &Config,
    whole: &stop::Whole,
    show: fn(&headla_core::DemoPasswords),
) -> Result<Started, StartError> {
    let plan = plan(cfg)?;
    plan.warnings
        .iter()
        .for_each(|w| warn(format_args!("warning: {w}")));
    let (db, project, guard) = connect(&plan).await?;
    let repos = Repositories::postgres(&db);
    let cache = Arc::new(Cache::new(&cfg.redis_url, &cfg.cache_prefix));
    let keys = secret::keyring(plan.secret, &project.secret);
    let mailer = mail::mailer(cfg, &keys, &repos, &plan.hosts);
    let jobs_outbox = Arc::new(headla_mail::JobOutbox::new(
        repos.outbox.clone(),
        mailer.clone(),
    ));
    // No invite or reset goes out while its link would be plain http:// to another machine.
    let links =
        headla_core::transport::links_problem(&cfg.public_url, cfg.public_url_given, &plan.allowed);
    let outbox = Arc::new(headla_mail::LinkGuard::new(jobs_outbox, links));
    let breach = pwned::PwnedRange::of(cfg, &plan.hosts);
    let services = Arc::new(
        Services::new_with(
            repos.clone(),
            cache,
            (keys.clone(), outbox, cfg.public_url.clone()),
            (Arc::new(breach), plan.hosts),
        )
        .with_files(plan.files.storage, plan.files.limits)
        .with_secret_warning(plan.secret_warning),
    );
    // An item event is written with its change, so webhooks hear every change, whichever process wrote it.
    services
        .ctx
        .start_jobs_on(&headla_services::automations::events());
    let prepared = async {
        files::claim(&services.files.owner(), plan.files.own_place).await?;
        let demo = plan.demo.filter(|_| !project.seeded);
        if let Some(passwords) = &demo {
            demo::add(&services, passwords, (whole, show)).await?;
        }
        prepare(&services).await.map(|()| demo)
    };
    let prepared = prepared.await;
    guard.release().await;
    let demo = prepared?;
    db.index_long_texts();
    services.ctx.written().await;
    let edge = Edge {
        origins: Arc::new(plan.origins),
        ..Edge::new(&services, plan.proxies, plan.limits).with_tls(cfg.tls_cert.is_some())
    };
    Ok(Started {
        db,
        repos,
        services,
        mailer,
        edge,
        keys,
        log_export: cfg.log_export.clone(),
        demo,
    })
}

/// A connection string safe to print.
pub fn shown(url: &str) -> String {
    redact(url)
}
