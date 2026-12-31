//! The security events of the process itself (issue #78; OWASP Logging Vocabulary start-up and
//! shut-down events; ASVS 5.0.0 V16.3.4: security control failures such as a failed TLS connection to a
//! backend are logged). Requests that are refused are logged by `headla-api`; these are about the
//! server: it started, it stopped, a connection it needs failed, a client could not finish a TLS
//! handshake. Same target (`headla::security`), same rule: text that came from outside goes through
//! `headla_core::log::safe`, and no secret is ever written.

use crate::output::warn;
use headla_core::log::safe;
use headla_db::Account;

/// The server started (`serve` or `worker`).
pub fn started(what: &str, tls: bool, workers: bool) {
    tracing::info!(
        target: "headla::security",
        event = "sys_startup",
        "event=sys_startup what={what} version={} tls={tls} workers={workers}",
        env!("CARGO_PKG_VERSION")
    );
}

/// The server is stopping on purpose.
pub fn stopping(what: &str) {
    tracing::info!(target: "headla::security", event = "sys_shutdown", "event=sys_shutdown what={what}");
}

/// A connection the server needs failed at start-up (`component` is `postgres`; the reason is the
/// error text, which never holds a password: addresses are redacted before they are put in it).
/// An outage of Redis is logged by the cache itself, once, with its recovery (`sys_connect_ok`).
pub fn connect_failed(component: &str, reason: &str) {
    tracing::error!(
        target: "headla::security",
        event = "sys_connect_fail",
        "event=sys_connect_fail component={component} reason={}",
        safe(reason)
    );
}

/// Say on stderr that the database account has rights Headla does not need, and which are enough (issue #1504). It is an event only for a
/// database on another machine; on this one it is most often a developer's own.
pub fn database_account(account: &Account) {
    if account.needless.is_empty() {
        return;
    }
    let (kind, name) = (
        if account.local { "note" } else { "warning" },
        safe(&account.name),
    );
    warn(format_args!(
        "{kind}: The database account \"{name}\" has {}, which Headla does not need. The owner of its database with CREATEROLE is enough \
         (see docs/connections.md).",
        account.needless.join(" and ")
    ));
    if !account.local {
        tracing::warn!(
            target: "headla::security",
            event = "sys_database_account",
            "event=sys_database_account account={name} rights={}",
            account.needless.join(",")
        );
    }
}

/// A client could not finish the TLS handshake (a plain-HTTP client, an old protocol, a timeout).
pub fn handshake_failed(client: &std::net::SocketAddr, reason: &str) {
    tracing::info!(
        target: "headla::security",
        event = "sys_tls_handshake_fail",
        "event=sys_tls_handshake_fail client={client} reason={}",
        safe(reason)
    );
}
