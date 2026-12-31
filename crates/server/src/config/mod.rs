//! Configuration from the environment, in one place: this folder is the only code that reads an environment
//! variable. `Config` holds the database, cache, schema, mail and network settings; `vars` (one file per domain) reads the
//! other variables the server needs (the server secret, the log export, the log format, the retention of the
//! activity list); `parse` turns the text of a variable into a value.

use headla_cache::DEFAULT_REDIS_URL;
use headla_db::DEFAULT_DATABASE_URL;
use headla_mail::Mode;
use std::path::PathBuf;

#[cfg(test)]
mod config_tests;
mod parse;
#[cfg(test)]
#[cfg(unix)]
mod secret_tests;
mod vars;
#[cfg(test)]
mod vars_tests;

pub use parse::{demo_from, mail_from, workers_from};
// Every public item of the files of `vars/` (issue #297: a new variable edits no list here).
pub use vars::*;

/// Default HTTP port.
pub const DEFAULT_PORT: u16 = 8800;

#[derive(Clone)]
pub struct Config {
    pub database_url: String,
    /// A PEM file with the CA to trust for TLS to PostgreSQL (`DATABASE_CA_FILE`).
    pub database_ca_file: Option<String>,
    pub redis_url: String,
    /// PostgreSQL schema to work in (None = the server default, normally `public`).
    pub pg_schema: Option<String>,
    /// Prefix for every Redis key.
    pub cache_prefix: String,
    /// Add demo content and the demo logins to an empty project (`--demo` or
    /// `HEADLA_DEMO=1`). Off by default: an empty project shows the first-run setup.
    pub demo: bool,
    /// One password for the three demo logins (`HEADLA_DEMO_PASSWORD`); it has to pass the
    /// password policy. Unset: every demo login gets its own random password.
    pub demo_password: Option<String>,
    /// Let a demo listen on an address other machines can reach (`--demo-public`).
    pub demo_public: bool,
    /// Run the background job workers inside the web server (the default).
    /// `HEADLA_WORKERS=0` or `--no-workers` leaves them to `headla worker`.
    pub workers: bool,
    /// Where email goes: SMTP (the default) or, with `HEADLA_MAIL=log`, to the log and
    /// the folder `HEADLA_MAIL_DIR` (default `target/mail-outbox`), for development.
    pub mail: Mode,
    /// A folder of template files that replace the built-in email texts (`HEADLA_MAIL_TEMPLATES`).
    pub mail_templates: Option<PathBuf>,
    /// The address of this server as people reach it, for links in emails
    /// (`HEADLA_PUBLIC_URL`, for example `https://cms.example.com`).
    pub public_url: String,
    /// True when `HEADLA_PUBLIC_URL` is set; otherwise the address is the one the server listens on (`listening_at`).
    pub public_url_given: bool,
    /// The host the web server listens on (`listening_at`); empty in a process that listens nowhere, such as `headla worker`.
    pub host: String,
    /// Reverse proxies that are believed about the client (`HEADLA_TRUSTED_PROXIES`, addresses and
    /// CIDR ranges). Empty: the client address is the peer of the connection.
    pub trusted_proxies: String,
    /// The one header of theirs that is read (`HEADLA_PROXY_HEADER`: `x-forwarded-for`, the default, or `forwarded`).
    pub proxy_header: String,
    /// The websites whose pages may read the API in a browser (`HEADLA_ALLOWED_ORIGINS`, origins
    /// separated by commas, or `none`). Empty: every website.
    pub allowed_origins: String,
    /// Reads a minute one caller may make (`HEADLA_RATE_LIMIT`, default 600; 0 is no limit).
    pub rate_limit: String,
    /// Writes a minute one caller may make (`HEADLA_RATE_LIMIT_WRITES`, default 120).
    pub rate_limit_writes: String,
    /// Seconds PostgreSQL may work on one query of a request (`HEADLA_QUERY_SECONDS`, default 30).
    pub query_seconds: String,
    /// Certificate chain and private key (PEM files) of the TLS listener (`HEADLA_TLS_CERT`,
    /// `HEADLA_TLS_KEY`). Both or neither; without them the server speaks plain HTTP.
    pub tls_cert: Option<String>,
    pub tls_key: Option<String>,
    /// The services and hosts that may be reached without encryption (`HEADLA_ALLOW_PLAINTEXT`).
    pub allow_plaintext: String,
    /// Where the bytes of the files are kept: `HEADLA_FILES_DRIVER` and the variables of every storage driver (values never printed).
    pub files_storage: headla_services::files::choice::StorageChoice,
    /// The variables that name the server secret (never printed).
    pub secret: SecretVars,
    /// The sinks of the log export the operator named (values never printed).
    pub log_export: crate::export::Settings,
    /// The files of secrets that every account of the machine may read, as warnings to print at start.
    pub secret_warnings: Vec<String>,
    /// The service that knows leaked passwords (`HEADLA_PWNED_URL`), asked when that check is on in the settings.
    pub pwned_url: String,
    /// True when `HEADLA_PWNED_URL` is set; otherwise the service is the public one, which `outbound_hosts` has to cover.
    pub pwned_url_given: bool,
    /// The hosts that Headla may call (`HEADLA_OUTBOUND_HOSTS`, host names and `*.example.com` separated by commas). Empty: every host.
    pub outbound_hosts: String,
}

impl std::fmt::Debug for Config {
    /// The passwords in the connection addresses and the demo password are left out.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("database_url", &headla_db::redact(&self.database_url))
            .field("redis_url", &headla_db::redact(&self.redis_url))
            .field("pg_schema", &self.pg_schema)
            .field("demo", &self.demo)
            .field(
                "demo_password",
                &self.demo_password.as_ref().map(|_| "[redacted]"),
            )
            .field("workers", &self.workers)
            .field("mail", &self.mail)
            .field("public_url", &self.public_url)
            .field("public_url_given", &self.public_url_given)
            .field("host", &self.host)
            .field("trusted_proxies", &self.trusted_proxies)
            .field("proxy_header", &self.proxy_header)
            .field("allowed_origins", &self.allowed_origins)
            .field("tls", &self.tls_cert.is_some())
            .field("allow_plaintext", &self.allow_plaintext)
            .field("outbound_hosts", &self.outbound_hosts)
            .field("files_storage", &self.files_storage)
            .field("secret", &self.secret)
            .field("log_export", &self.log_export)
            .finish_non_exhaustive()
    }
}

/// What the name of the schema of a check run starts with; the run follows.
pub const CHECK_SCHEMA: &str = "headla_check_";

/// The address links in emails point to when nothing else is set.
pub const DEFAULT_PUBLIC_URL: &str = "http://127.0.0.1:8800";

/// The address of a server that listens on `host` and `port` (issue #263): an address that listens on every interface (in any
/// spelling) is reached on this machine at 127.0.0.1, and an IPv6 host is written in brackets, once. The default port of the scheme
/// is left out, as the browser's `location.origin` leaves it out (issue #433).
pub fn default_public_url(scheme: &str, host: &str, port: u16) -> String {
    let bare = host.trim().trim_start_matches('[').trim_end_matches(']');
    let any = bare.is_empty()
        || bare
            .parse::<std::net::IpAddr>()
            .is_ok_and(|ip| ip.is_unspecified());
    let host = match bare {
        _ if any => "127.0.0.1".to_string(),
        h if h.contains(':') => format!("[{h}]"),
        h => h.to_string(),
    };
    let default_port = matches!((scheme, port), ("https", 443) | ("http", 80));
    if default_port {
        format!("{scheme}://{host}")
    } else {
        format!("{scheme}://{host}:{port}")
    }
}

impl Config {
    /// The configuration as the environment gives it (a non-default `DB_SCHEMA` gets its own cache keys), or why a secret cannot be
    /// read: both `NAME` and `NAME_FILE` are set, or the file cannot be used (issue #1502).
    pub fn from_env() -> Result<Config, String> {
        let var = vars::var;
        let secrets = vars::Secrets::default();
        let secret = |name: &str| secrets.read(name);
        let schema = var("DB_SCHEMA");
        let public = var("HEADLA_PUBLIC_URL").unwrap_or_else(|| vars::garbled("HEADLA_PUBLIC_URL"));
        let public = Some(public.trim().to_string()).filter(|u| !u.is_empty());
        let mut config = Config {
            database_url: secret("DATABASE_URL").unwrap_or_else(|| DEFAULT_DATABASE_URL.into()),
            database_ca_file: var("DATABASE_CA_FILE").filter(|f| !f.is_empty()),
            redis_url: secret("REDIS_URL").unwrap_or_else(|| DEFAULT_REDIS_URL.into()),
            cache_prefix: match &schema {
                Some(s) => format!("headla:{s}:"),
                None => "headla:".into(),
            },
            pg_schema: schema,
            demo: demo_from(var("HEADLA_DEMO").as_deref()),
            demo_password: secret("HEADLA_DEMO_PASSWORD").filter(|p| !p.is_empty()),
            demo_public: false,
            workers: workers_from(var("HEADLA_WORKERS").as_deref()),
            mail: vars::mail_mode(),
            mail_templates: vars::mail_templates(),
            public_url: public.clone().unwrap_or_else(|| DEFAULT_PUBLIC_URL.into()),
            public_url_given: public.is_some(),
            host: String::new(),
            trusted_proxies: var("HEADLA_TRUSTED_PROXIES").unwrap_or_default(),
            proxy_header: var("HEADLA_PROXY_HEADER")
                .unwrap_or_else(|| vars::garbled("HEADLA_PROXY_HEADER")),
            allowed_origins: var("HEADLA_ALLOWED_ORIGINS")
                .unwrap_or_else(|| vars::garbled("HEADLA_ALLOWED_ORIGINS")),
            rate_limit: var("HEADLA_RATE_LIMIT").unwrap_or_default(),
            rate_limit_writes: var("HEADLA_RATE_LIMIT_WRITES").unwrap_or_default(),
            query_seconds: var("HEADLA_QUERY_SECONDS").unwrap_or_default(),
            tls_cert: var("HEADLA_TLS_CERT").filter(|v| !v.is_empty()),
            tls_key: var("HEADLA_TLS_KEY").filter(|v| !v.is_empty()),
            allow_plaintext: var("HEADLA_ALLOW_PLAINTEXT").unwrap_or_default(),
            files_storage: vars::files_storage(secret),
            secret: vars::secret_vars(secret),
            log_export: vars::log_export(secret),
            secret_warnings: vec![],
            pwned_url: vars::pwned_url(),
            pwned_url_given: vars::own_pwned_url().is_some(),
            outbound_hosts: var("HEADLA_OUTBOUND_HOSTS")
                .unwrap_or_else(|| vars::garbled("HEADLA_OUTBOUND_HOSTS")),
        };
        config.secret_warnings = secrets.finish()?;
        Ok(config)
    }

    /// Checks run in their own PostgreSQL schema, Redis key space and place for the files, removed
    /// afterwards ([`Started::discard`](crate::Started::discard)), so they never touch real content. `name` tells projects of
    /// one check run apart; `demo` says whether the project gets demo content.
    pub fn for_check(id: u32, name: &str, demo: bool) -> Result<Config, String> {
        let cfg = Config::from_env()?;
        let run = format!("{name}_{id}");
        Ok(Config {
            files_storage: vars::files_of_a_check(cfg.files_storage, &run),
            pg_schema: Some(format!("{CHECK_SCHEMA}{run}")),
            cache_prefix: format!("headla:check:{name}:{id}:"),
            demo,
            // A check writes its mail to a folder of its own, and never to a real server.
            mail: Mode::Log(std::env::temp_dir().join(format!("headla-check-mail-{name}-{id}"))),
            mail_templates: None,
            public_url: DEFAULT_PUBLIC_URL.into(),
            public_url_given: false,
            ..cfg
        })
    }

    /// The public address of a server that listens on `host` and `port`, unless `HEADLA_PUBLIC_URL` gave one (issue #263).
    /// The redirect addresses of the providers and the links in emails are then the addresses people really use.
    pub fn listening_at(mut self, host: &str, port: u16) -> Config {
        if !self.public_url_given {
            let scheme = if self.tls_cert.is_some() {
                "https"
            } else {
                "http"
            };
            self.public_url = default_public_url(scheme, host, port);
        }
        self.host = host.into();
        self
    }
}
