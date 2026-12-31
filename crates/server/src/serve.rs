//! `headla serve`: start the API and the web admin and run until Ctrl+C or SIGTERM.

use headla::output::{say, warn};
use headla::stop::REQUESTS_LIMIT;
use headla::tls::{reload_on_hangup, Tls, TlsListener};
use headla::{connections, demo, jobs, shown, start_showing, Config};
use std::future::Future;
use std::path::Path;
use std::sync::Arc;
use tokio::task::JoinHandle;

/// Tell where everything is.
async fn banner(
    cfg: &Config,
    (scheme, addr): (&str, &str),
    workers: bool,
    services: &headla_services::Services,
) {
    let url = format!("{scheme}://{addr}");
    say("Headla is running.");
    say(format_args!("  Admin:   {url}/admin"));
    say(format_args!("  API:     {url}/items/<collection>"));
    say(format_args!(
        "  Storage: PostgreSQL {}",
        shown(&cfg.database_url)
    ));
    say(format_args!("  Cache:   Redis {}", shown(&cfg.redis_url)));
    if workers {
        say("  Jobs:    workers run here (`headla worker` runs more)");
    } else {
        say("  Jobs:    no workers here; run `headla worker`");
    }
    if services.setup.needed().await.unwrap_or(false) {
        say(format_args!(
            "First run: open {url}/admin to create the first superuser."
        ));
    }
}

/// `cfg` with what the command line added: `--demo`, `--demo-public`, `--no-workers`.
fn config(mut cfg: Config, options: (bool, bool), workers: bool) -> Config {
    cfg.demo |= options.0;
    cfg.demo_public = options.1;
    cfg.workers &= workers;
    cfg
}

/// The certificate and key when TLS is asked for: both files or neither, and readable.
fn tls_of(cfg: &Config) -> Result<Option<Arc<Tls>>, String> {
    match (&cfg.tls_cert, &cfg.tls_key) {
        (None, None) => Ok(None),
        (Some(cert), Some(key)) => Tls::load(Path::new(cert), Path::new(key)).map(Some),
        _ => Err("HEADLA_TLS_CERT and HEADLA_TLS_KEY go together: set both or neither".into()),
    }
}

/// Serve the app on `listener` in the background: over TLS when there is a certificate, else plain. The task ends when `asked` has ended and
/// the open requests have finished, or their time is over.
/// The scheme people use and the task, or None when the TLS listener could not start.
fn listen(
    tls: Option<Arc<Tls>>,
    listener: tokio::net::TcpListener,
    (services, edge): (Arc<headla_services::Services>, headla_api::Edge),
    addr: &str,
    asked: impl Future<Output = ()> + Send + 'static,
) -> Option<(&'static str, JoinHandle<()>)> {
    let stop = (asked, REQUESTS_LIMIT);
    let Some(tls) = tls else {
        let serving = connections::serve_until(listener, services, edge, stop);
        return Some(("http", tokio::spawn(serving)));
    };
    reload_on_hangup(tls.clone());
    let Ok(listener) = TlsListener::start(listener, tls, edge.holds.connections) else {
        warn(format_args!("could not listen on {addr}"));
        return None;
    };
    let serving = connections::serve_until(listener, services, edge, stop);
    Some(("https", tokio::spawn(serving)))
}

/// Ends when somebody asked the server to stop, which is said and logged.
async fn told_to_stop(asked: impl Future<Output = ()>) {
    asked.await;
    headla::security::stopping("serve");
    say("Stopping: open requests and running jobs finish first…");
}

/// What can be wrong before anything starts: a demo on a public address, a TLS pair that cannot be
/// used, and a public address with neither TLS nor a trusted proxy that nobody allowed.
fn precheck(host: &str, cfg: &Config) -> Result<Option<Arc<Tls>>, String> {
    if let Some(why) = demo::listen_problem(host, cfg.demo, cfg.demo_public) {
        return Err(why);
    }
    let tls = tls_of(cfg)?;
    let secured = tls.is_some() || !cfg.trusted_proxies.trim().is_empty();
    let allowed = headla_core::transport::Allowed::parse(&cfg.allow_plaintext);
    if let Some(warning) = headla_core::transport::listen_check(host, secured, &allowed)? {
        warn(format_args!("warning: {warning}"));
    }
    // A list that does not parse is no "empty list": the start stops on it later (`edge::proxies_from`) and says why.
    let proxies = headla_core::TrustedProxies::parse(&cfg.trusted_proxies).ok();
    if let Some(warning) = proxies.and_then(|p| p.start_warning(tls.is_some())) {
        tracing::warn!(event = "proxy_not_trusted", "{warning}");
    }
    Ok(tls)
}

/// Say so when the cache cannot be reached: Headla reads straight from PostgreSQL then.
async fn warn_without_redis(cfg: &Config, services: &headla_services::Services) {
    if !services.ctx.cache.is_up().await {
        // The cache itself logged the `sys_connect_fail` event (headla-cache, `outage.rs`).
        warn(format_args!(
            "Redis at {} is not reachable; reading straight from PostgreSQL.",
            shown(&cfg.redis_url)
        ));
    }
}

pub async fn run(
    cfg: Config,
    (host, port): (&str, u16),
    options: (bool, bool),
    workers: bool,
) -> i32 {
    let cfg = config(cfg, options, workers).listening_at(host, port);
    let tls = match precheck(host, &cfg) {
        Ok(t) => t,
        Err(why) => {
            warn(why);
            return 2;
        }
    };
    let mut asked = Box::pin(headla::stop::asked());
    let whole = headla::stop::Whole::default();
    // The demo logins are shown as soon as they exist: what comes after can fail or be stopped, and no later start shows them.
    let start = start_showing(&cfg, &whole, demo::print_logins);
    let started = match headla::stop::unless_asked(&mut asked, start, &whole).await {
        Ok(None) => {
            headla::security::stopping("serve");
            return 0;
        }
        Ok(Some(s)) => s,
        Err(e) => {
            warn(e);
            return 1;
        }
    };
    let services = started.services.clone();
    let workers = cfg.workers.then(|| jobs::run(&started));
    let exporter = headla::export::start(&started.db, &started.log_export);
    warn_without_redis(&cfg, &services).await;
    services.ctx.listen_for_policy_changes();
    let addr = format!("{host}:{port}");
    let listener = match tokio::net::TcpListener::bind(&addr).await {
        Ok(l) => l,
        Err(e) => {
            warn(format_args!("could not listen on {addr}: {e}"));
            return 1;
        }
    };
    let asked = told_to_stop(asked);
    let Some((scheme, serving)) = listen(
        tls,
        listener,
        (services.clone(), started.edge.clone()),
        &addr,
        asked,
    ) else {
        return 1;
    };
    banner(&cfg, (scheme, &addr), workers.is_some(), &services).await;
    headla::security::started("serve", scheme == "https", workers.is_some());
    say("Press Ctrl+C to stop.");
    let code = headla::stop::code_of(serving).await;
    headla::stop::in_background(workers, exporter).await;
    code
}

#[cfg(test)]
mod tests {
    use super::*;

    fn config(trusted_proxies: &str, allow_plaintext: &str) -> Config {
        Config {
            trusted_proxies: trusted_proxies.into(),
            allow_plaintext: allow_plaintext.into(),
            tls_cert: None,
            tls_key: None,
            demo: false,
            ..Config::from_env().unwrap()
        }
    }

    #[test]
    fn a_public_address_starts_only_with_a_trusted_proxy_or_the_operators_word_and_this_machine_always(
    ) {
        let _one_at_a_time = PRECHECK.lock().unwrap_or_else(|e| e.into_inner());
        let refused = precheck("0.0.0.0", &config("", ""))
            .err()
            .unwrap_or_default();
        assert!(
            refused.contains("0.0.0.0") && refused.contains("HEADLA_ALLOW_PLAINTEXT"),
            "{refused}"
        );
        assert!(precheck("192.168.1.20", &config("", "postgres,redis")).is_err());
        for local in ["127.0.0.1", "localhost", "::1"] {
            assert!(precheck(local, &config("", "")).is_ok(), "{local}");
        }
        assert!(
            precheck("0.0.0.0", &config("10.0.0.0/8", "")).is_ok(),
            "a trusted proxy ends TLS"
        );
        assert!(
            precheck("0.0.0.0", &config("  ", "")).is_err(),
            "blank is no proxy"
        );
        for allow in ["listen", "0.0.0.0"] {
            assert!(precheck("0.0.0.0", &config("", allow)).is_ok(), "{allow}");
        }
    }

    /// Keeps what a `tracing` subscriber writes, to read the events `precheck` logs.
    #[derive(Clone, Default)]
    struct Sink(Arc<std::sync::Mutex<Vec<u8>>>);

    impl std::io::Write for Sink {
        fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
            if let Ok(mut all) = self.0.lock() {
                all.extend_from_slice(buf);
            }
            Ok(buf.len())
        }
        fn flush(&mut self) -> std::io::Result<()> {
            Ok(())
        }
    }

    /// The tests that run `precheck` take turns: a warning logged on another thread while a capture rebuilds the
    /// `tracing` interest cache could leave the captured callsite switched off, and the capture empty.
    static PRECHECK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    /// What `precheck` logs for `cfg` on this machine.
    fn logged_by_precheck(cfg: &Config) -> String {
        let _one_at_a_time = PRECHECK.lock().unwrap_or_else(|e| e.into_inner());
        let sink = Sink::default();
        let writer = sink.clone();
        let subscriber = tracing_subscriber::fmt()
            .with_writer(move || writer.clone())
            .with_ansi(false)
            .finish();
        tracing::subscriber::with_default(subscriber, || {
            tracing::callsite::rebuild_interest_cache();
            assert!(precheck("127.0.0.1", cfg).is_ok());
        });
        let text = sink.0.lock().map(|v| v.clone()).unwrap_or_default();
        String::from_utf8_lossy(&text).into_owned()
    }

    #[test]
    fn a_start_without_tls_or_a_trusted_proxy_logs_that_a_proxy_in_front_is_not_trusted() {
        // Issue #627: behind a proxy nobody listed, every client counts as the proxy's address.
        let warned = logged_by_precheck(&config("", ""));
        assert!(
            warned.contains("proxy_not_trusted") && warned.contains("HEADLA_TRUSTED_PROXIES"),
            "{warned}"
        );
        let listed = logged_by_precheck(&config("10.0.0.0/8", ""));
        assert!(!listed.contains("proxy_not_trusted"), "{listed}");
        assert!(!listed.contains("HEADLA_TRUSTED_PROXIES"), "{listed}");
        // Issue #751: a list that does not parse is not "no trusted proxy"; the start stops on it with its own message.
        let broken = logged_by_precheck(&config("10.0.0.1, not-an-address", ""));
        assert!(!broken.contains("proxy_not_trusted"), "{broken}");
    }

    #[test]
    fn a_certificate_without_its_key_still_stops_the_start() {
        let _one_at_a_time = PRECHECK.lock().unwrap_or_else(|e| e.into_inner());
        let lonely = Config {
            tls_cert: Some("/no/such/cert.pem".into()),
            tls_key: None,
            ..config("", "")
        };
        assert!(precheck("127.0.0.1", &lonely)
            .err()
            .is_some_and(|e| e.contains("go together")));
    }
}
