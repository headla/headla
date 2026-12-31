//! The settings of a start, read and checked before any connection is made.

use super::{demo, edge, files, query_limit, secret, Config, StartError};
use headla_core::transport::{links_problem, postgres_url, redis_check, Allowed};
use headla_db::DbConfig;

/// What can be wrong with the settings, found before any connection is made.
pub(super) struct Plan {
    /// The secrets the operator gave (`HEADLA_SECRET` and the others), when any.
    pub(super) secret: Option<secret::Given>,
    /// The database as it is connected to: a remote host without `sslmode` gets `verify-full`.
    pub(super) database: DbConfig,
    /// What was accepted that is weaker than it should be, to print at start.
    pub(super) warnings: Vec<String>,
    /// The one of them that the settings page repeats: the secret is kept in the database it protects.
    pub(super) secret_warning: Option<String>,
    /// What `HEADLA_ALLOW_PLAINTEXT` names.
    pub(super) allowed: Allowed,
    /// The demo logins to make (`--demo`), with their passwords.
    pub(super) demo: Option<headla_core::DemoPasswords>,
    pub(super) proxies: headla_core::TrustedProxies,
    pub(super) origins: headla_core::AllowedOrigins,
    /// The hosts that Headla may call.
    pub(super) hosts: headla_core::net::hosts::OutboundHosts,
    pub(super) limits: headla_core::ApiLimits,
    /// Where the bytes of the files are kept and what may be uploaded.
    pub(super) files: files::FilesPlan,
}

/// Read and check the settings: a weak secret, an unencrypted connection to another machine that nobody allowed, a demo password that fails
/// the password policy, a wrong web address and unreadable proxies, websites or limits stop the start before anything is touched.
pub(super) fn plan(cfg: &Config) -> Result<Plan, StartError> {
    let secret = secret::of(cfg)?;
    let allowed = Allowed::parse(&cfg.allow_plaintext);
    let (database, db_warning) = checked_database(cfg, &allowed)?;
    let redis_warning = redis_check(&cfg.redis_url, &allowed).map_err(StartError::Plaintext)?;
    let pwned_warning = edge::addresses_check(cfg, &allowed)?;
    let export_warning = cfg
        .log_export
        .check(&allowed)
        .map_err(StartError::Plaintext)?;
    let files = files::plan(cfg, &allowed)?;
    let secret_warning = secret::kept_with_the_data(
        secret.as_ref(),
        &cfg.host,
        &cfg.public_url,
        &cfg.trusted_proxies,
    );
    let found = [
        secret_warning.clone(),
        files.warning.clone(),
        db_warning,
        redis_warning,
        pwned_warning,
        export_warning,
        links_problem(&cfg.public_url, cfg.public_url_given, &allowed),
    ];
    let warnings = cfg.secret_warnings.iter().cloned();
    let warnings = warnings.chain(found.into_iter().flatten()).collect();
    Ok(Plan {
        secret,
        database,
        warnings,
        secret_warning,
        allowed,
        demo: cfg.demo.then(|| demo::passwords(cfg)).transpose()?,
        proxies: edge::proxies_from(&cfg.trusted_proxies, &cfg.proxy_header)
            .map_err(StartError::Edge)?,
        origins: edge::origins_from(&cfg.allowed_origins).map_err(StartError::Edge)?,
        hosts: edge::hosts_from(&cfg.outbound_hosts).map_err(StartError::Edge)?,
        limits: edge::limits_from(&cfg.rate_limit, &cfg.rate_limit_writes)
            .map_err(StartError::Edge)?,
        files,
    })
}

/// The database of `cfg` as it is connected to, and the warning when its connection is weaker than it should be: another machine that may
/// be reached without encryption is refused unless `allowed` names it.
fn checked_database(
    cfg: &Config,
    allowed: &Allowed,
) -> Result<(DbConfig, Option<String>), StartError> {
    let (machine, mode) = headla_db::target(&cfg.database_url)?;
    let (database_url, warning) =
        postgres_url(&cfg.database_url, &machine, mode, allowed).map_err(StartError::Plaintext)?;
    let database = DbConfig {
        database_url,
        pg_schema: cfg.pg_schema.clone(),
        ca_file: cfg.database_ca_file.clone(),
        request_limit: query_limit::from_text(&cfg.query_seconds)
            .map_err(StartError::QueryLimit)?,
    };
    Ok((database, warning))
}

/// The database of `cfg` for a command that touches it before a start: only when the settings pass `plan`.
/// The address a start listens on and its certificate are not checked here: such a command opens no listener.
pub fn database(cfg: &Config) -> Result<DbConfig, StartError> {
    Ok(plan(cfg)?.database)
}
