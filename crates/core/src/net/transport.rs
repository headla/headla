//! Which connections may travel unencrypted. A connection to another machine without TLS lets
//! anyone on the path read the passwords, tokens and one-time links in it, so Headla refuses it
//! unless the operator names it in `HEADLA_ALLOW_PLAINTEXT` (OWASP ASVS 5.0.0 V12.3.1: an encrypted
//! protocol "for all inbound and outbound connections ... and the server must not fall back to
//! insecure or unencrypted protocols"; V12.3.2: TLS clients validate certificates; RFC 8314
//! section 5.2: validation on by default, and turning it off is a deliberate choice).
//!
//! A host on this machine (`localhost`, `127.0.0.0/8`, `::1`, a unix socket) is exempt: nothing
//! leaves the machine. Pure code: it reads text, it opens no connection.

use std::net::IpAddr;

/// Is `host` this machine: `localhost`, a loopback address, or a unix-socket path?
pub fn is_local_host(host: &str) -> bool {
    let h = without_brackets(host.trim());
    if h.is_empty() || h.starts_with('/') || h.starts_with("%2F") || h.starts_with("%2f") {
        return true;
    }
    if h.eq_ignore_ascii_case("localhost") || h.to_ascii_lowercase().ends_with(".localhost") {
        return true;
    }
    h.parse::<IpAddr>()
        .is_ok_and(|ip| ip.to_canonical().is_loopback())
}

/// `host` without the brackets that an IPv6 address has in a URL.
pub fn without_brackets(host: &str) -> &str {
    host.trim_matches(|c| c == '[' || c == ']')
}

/// What `HEADLA_ALLOW_PLAINTEXT` names: services (`postgres`, `redis`, `smtp`, `pwned`, `links`, `listen`, `export`) and host
/// names, separated by commas or spaces. A host name allows every service on that host.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Allowed {
    entries: Vec<String>,
}

impl Allowed {
    pub fn parse(text: &str) -> Allowed {
        let entries = text
            .split(|c: char| c == ',' || c.is_whitespace())
            .map(|e| without_brackets(e).to_ascii_lowercase())
            .filter(|e| !e.is_empty())
            .collect();
        Allowed { entries }
    }

    /// Is the service `service` on `host` named?
    pub fn names(&self, service: &str, host: &str) -> bool {
        let host = without_brackets(host).to_ascii_lowercase();
        self.entries.iter().any(|e| e == service || *e == host)
    }
}

/// The host of `text` after its scheme: past `user:password@`, before the port, the path, the query or the fragment.
pub fn host_of(text: &str) -> String {
    let rest = text.split_once("://").map_or(text, |(_, r)| r);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let hostport = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    // In a list of hosts the first one decides.
    let first = hostport.split(',').next().unwrap_or("");
    match first.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or("").to_string(),
        None => first.split(':').next().unwrap_or("").to_string(),
    }
}

fn refusal(what: &str, host: &str, why: &str, service: &str) -> String {
    format!(
        "{what} goes to {host}, which is not this machine, {why}. Use an encrypted connection (see \
         docs/connections.md), or accept the risk by naming it in HEADLA_ALLOW_PLAINTEXT \
         (`{service}` or `{host}`)."
    )
}

/// What to do with `DATABASE_URL`, whose connections reach `host` and which names the TLS `mode` (both from `headla_db::target`: the
/// driver also reads `hostaddr` and the environment, and of several modes it uses the last one): the URL to use (a remote
/// host without a mode gets `sslmode=verify-full`), and a warning when the operator accepted something weaker. An error
/// when a remote host would be reached without a guarantee of encryption (`disable`, `allow`,
/// `prefer`) or of the server's identity (`require`, which does not check the certificate;
/// PostgreSQL documentation, "Protection Provided in Different Modes") and nobody allowed it.
pub fn postgres_url(
    url: &str,
    host: &str,
    mode: Option<&str>,
    allowed: &Allowed,
) -> Result<(String, Option<String>), String> {
    if is_local_host(host) {
        return Ok((url.to_string(), None));
    }
    let ok = allowed.names("postgres", host);
    match mode {
        None if ok => Ok((url.to_string(), Some(format!(
            "DATABASE_URL has no sslmode and {host} is not this machine: the connection may be unencrypted (allowed by HEADLA_ALLOW_PLAINTEXT)."
        )))),
        None => {
            // The driver reads nothing after a `#`, so the mode goes before it.
            let read = url.split('#').next().unwrap_or(url);
            let joiner = if read.contains('?') { '&' } else { '?' };
            Ok((format!("{read}{joiner}sslmode=verify-full"), None))
        }
        Some(m @ ("disable" | "allow" | "prefer")) if !ok => Err(refusal(
            "DATABASE_URL",
            host,
            &format!("with sslmode={m}, so the connection can be unencrypted"),
            "postgres",
        )),
        Some(m @ ("disable" | "allow" | "prefer")) => Ok((url.to_string(), Some(format!(
            "DATABASE_URL uses sslmode={m} for {host}: the connection may be unencrypted (allowed by HEADLA_ALLOW_PLAINTEXT)."
        )))),
        Some("require") if !ok => Err(refusal(
            "DATABASE_URL",
            host,
            "with sslmode=require, which encrypts but does not check the server's certificate, so a \
             machine in the middle can present its own. Use sslmode=verify-full with DATABASE_CA_FILE \
             when the provider's certificate authority is not a public one",
            "postgres",
        )),
        Some("require") => Ok((url.to_string(), Some(format!(
            "DATABASE_URL uses sslmode=require for {host}: encrypted, but the server's certificate is not checked, so a machine in the middle can present its own (allowed by HEADLA_ALLOW_PLAINTEXT). Use verify-full with DATABASE_CA_FILE."
        )))),
        Some(_) => Ok((url.to_string(), None)),
    }
}

/// The address Headla listens on (OWASP ASVS 5.0.0 V12.2.1: TLS for all connectivity between a client
/// and an external facing HTTP service, with no fall back to plain; OWASP REST Security Cheat Sheet,
/// "HTTPS": "Secure REST services must only provide HTTPS endpoints"). `secured` says that something
/// takes care of TLS in front of the listener: Headla's own certificate (`HEADLA_TLS_CERT`) or a
/// trusted proxy (`HEADLA_TRUSTED_PROXIES`) that ends it. A listener on another machine's address
/// without either serves passwords and tokens in clear, so it is an error unless `listen` or the
/// address itself is named in `HEADLA_ALLOW_PLAINTEXT`, and then it is a warning.
pub fn listen_check(
    host: &str,
    secured: bool,
    allowed: &Allowed,
) -> Result<Option<String>, String> {
    if secured || is_local_host(host) {
        return Ok(None);
    }
    if allowed.names("listen", host) {
        return Ok(Some(format!(
            "Headla listens on {host}, which other machines can reach, without TLS and without a trusted proxy: passwords and tokens travel in clear (allowed by HEADLA_ALLOW_PLAINTEXT)."
        )));
    }
    Err(format!(
        "Headla would listen on {host}, which other machines can reach, with plain HTTP: no certificate \
         (HEADLA_TLS_CERT and HEADLA_TLS_KEY) and no trusted proxy that ends TLS (HEADLA_TRUSTED_PROXIES), \
         so passwords and tokens would travel in clear. Serve HTTPS or put a proxy in front (see \
         docs/connections.md), listen on 127.0.0.1, or accept the risk by naming it in \
         HEADLA_ALLOW_PLAINTEXT (`listen` or `{host}`)."
    ))
}

/// `REDIS_URL`: an error for `redis://` to another machine unless allowed; a warning when allowed.
pub fn redis_check(url: &str, allowed: &Allowed) -> Result<Option<String>, String> {
    let host = host_of(url);
    if url.starts_with("rediss://") || is_local_host(&host) {
        return Ok(None);
    }
    if allowed.names("redis", &host) {
        return Ok(Some(format!(
            "REDIS_URL is redis:// for {host}, which is not this machine: unencrypted (allowed by HEADLA_ALLOW_PLAINTEXT)."
        )));
    }
    Err(refusal(
        "REDIS_URL",
        &host,
        "without TLS (redis://)",
        "redis",
    ))
}

/// `HEADLA_PWNED_URL`: an error for `http://` to another machine unless `pwned` or the host is named.
pub fn pwned_check(url: &str, allowed: &Allowed) -> Result<Option<String>, String> {
    plain_http_check(url, allowed, ("HEADLA_PWNED_URL", "pwned"), "unencrypted")
}

/// `HEADLA_LOG_EXPORT_URL`, where the log export sends the activity list and the security events: an
/// error for `http://` to another machine unless `export` or the host is named (OWASP ASVS 5.0.0
/// V16.4.3: logs are "securely transmitted" to a separate system).
pub fn export_check(url: &str, allowed: &Allowed) -> Result<Option<String>, String> {
    plain_http_check(
        url,
        allowed,
        ("HEADLA_LOG_EXPORT_URL", "export"),
        "the logs travel unencrypted",
    )
}

/// Whether `url` starts with `http://` (any case). `get` returns None when byte 7 is inside a character, so no text can panic.
fn is_plain_http(url: &str) -> bool {
    url.get(..7)
        .is_some_and(|start| start.eq_ignore_ascii_case("http://"))
}

/// The check of a setting `env` that holds an `http(s)://` address: nothing for HTTPS or this machine, a warning that says
/// `what` happens when `key` or the host is named in `HEADLA_ALLOW_PLAINTEXT`, and an error otherwise.
pub fn plain_http_check(
    url: &str,
    allowed: &Allowed,
    (env, key): (&str, &str),
    what: &str,
) -> Result<Option<String>, String> {
    let url = url.trim();
    let host = host_of(url);
    if !is_plain_http(url) || is_local_host(&host) {
        return Ok(None);
    }
    if allowed.names(key, &host) {
        return Ok(Some(format!(
            "{env} is http:// for {host}, which is not this machine: {what} (allowed by HEADLA_ALLOW_PLAINTEXT)."
        )));
    }
    Err(refusal(env, &host, "without TLS (http://)", key))
}

/// The email settings: an error for SMTP security `none` to another machine unless allowed; a
/// warning when allowed.
pub fn smtp_check(host: &str, security: &str, allowed: &Allowed) -> Result<Option<String>, String> {
    if security != "none" || is_local_host(host) {
        return Ok(None);
    }
    if allowed.names("smtp", host) {
        return Ok(Some(format!(
            "The mail server {host} is not this machine and the security is none: unencrypted (allowed by HEADLA_ALLOW_PLAINTEXT)."
        )));
    }
    Err(refusal(
        "The mail server",
        host,
        "with security \"none\"",
        "smtp",
    ))
}

/// Why links in email (invite, reset) cannot be made from `public_url`, or None when they can: a
/// link with a secret in it must not be `http://` on another machine (OWASP Forgot Password
/// Cheat Sheet, "URL Tokens": "Ensure that the URL is using HTTPS"; Authentication Cheat Sheet). `given` says whether
/// `HEADLA_PUBLIC_URL` set the address; otherwise it is the address the server listens on (issue #433).
pub fn links_problem(public_url: &str, given: bool, allowed: &Allowed) -> Option<String> {
    let url = public_url.trim();
    let plain = is_plain_http(url);
    let host = host_of(url);
    if !plain || is_local_host(&host) || allowed.names("links", &host) {
        return None;
    }
    let (what, fix) = if given {
        (format!("HEADLA_PUBLIC_URL is {url}"), "Set it")
    } else {
        (
            format!("HEADLA_PUBLIC_URL is not set, so the public address is {url}, the address the server listens on"),
            "Set HEADLA_PUBLIC_URL",
        )
    };
    Some(format!(
        "{what}: links with one-time secrets would travel unencrypted to {host}. \
         {fix} to the https:// address people use (see docs/connections.md), or name `links` in HEADLA_ALLOW_PLAINTEXT."
    ))
}

#[cfg(test)]
#[path = "transport_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "transport_postgres_tests.rs"]
mod postgres_tests;
