//! What the API needs from its surroundings besides the services: which reverse proxies to
//! believe about the client address, how many requests one caller may make, how many items one
//! answer holds, and which websites may read the answers from a browser.

use crate::http::extract::ToldOnce;
use crate::http::holds::Holds;
use headla_core::{AllowedOrigins, ApiLimits, MaxLimit, TrustedProxies};
use headla_services::{ApiLimiter, Services};
use std::sync::Arc;
use std::time::Duration;

/// Longest a client may take to send the line and the headers of a request, counted from the moment the connection waits for it.
pub const HEADERS_LIMIT: Duration = Duration::from_secs(30);
/// Longest the body of a request may stand still: every byte that arrives starts the time again.
pub const BODY_PAUSE_LIMIT: Duration = Duration::from_secs(30);

/// Longest the whole body of a request may take that is no upload (issue #1859): the pause alone lets a client send a byte now and then.
pub const BODY_LIMIT: Duration = Duration::from_secs(60);
/// Longest an answer may wait for the client to take in more of it: every byte that is sent on starts the time again.
pub const ANSWER_PAUSE_LIMIT: Duration = Duration::from_secs(30);
/// Longest all the waits of one answer for its client may take together, beside what its size adds (issue #1859).
pub const ANSWER_LIMIT: Duration = Duration::from_secs(60);
/// So many bytes that the client has taken in add a second to [`ANSWER_LIMIT`], so a large answer has the time it needs.
pub const ANSWER_BYTES_A_SECOND: u64 = 32 * 1024;

/// How slowly a client may send a request (issue #1487) and read the answer (issues #1562 and #1859; OWASP ASVS 5.0.0 V15.2.2). A server uses
/// the constants; a test gives shorter times.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadLimits {
    pub headers: Duration,
    pub body_pause: Duration,
    pub body: Duration,
    pub answer_pause: Duration,
    pub answer: Duration,
    pub answer_bytes_a_second: u64,
}

impl Default for ReadLimits {
    fn default() -> Self {
        ReadLimits {
            headers: HEADERS_LIMIT,
            body_pause: BODY_PAUSE_LIMIT,
            body: BODY_LIMIT,
            answer_pause: ANSWER_PAUSE_LIMIT,
            answer: ANSWER_LIMIT,
            answer_bytes_a_second: ANSWER_BYTES_A_SECOND,
        }
    }
}

#[derive(Clone)]
pub struct Edge {
    /// The proxies that are believed about the client, and the header they write.
    pub proxies: Arc<TrustedProxies>,
    /// Whether the log has named a header of theirs that is not read.
    pub told: Arc<ToldOnce>,
    /// The general rate limit.
    pub limiter: Arc<ApiLimiter>,
    /// This server ends TLS itself (`HEADLA_TLS_CERT`): every connection is encrypted, so every
    /// answer may carry `Strict-Transport-Security`.
    pub tls: bool,
    /// The most items one answer holds (`HEADLA_MAX_LIMIT`, issue #1490).
    pub max_limit: MaxLimit,
    /// The websites whose pages may read an answer in a browser (`HEADLA_ALLOWED_ORIGINS`).
    pub origins: Arc<AllowedOrigins>,
    /// How slowly a client may send a request and read the answer.
    pub read_limits: ReadLimits,
    /// What callers can hold open and in memory.
    pub holds: Holds,
}

impl std::fmt::Debug for Edge {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Edge").finish_non_exhaustive()
    }
}

impl Edge {
    /// An edge that shares the services' cache for its counters.
    pub fn new(services: &Services, proxies: TrustedProxies, limits: ApiLimits) -> Edge {
        Edge {
            proxies: Arc::new(proxies),
            told: Arc::default(),
            limiter: Arc::new(ApiLimiter::new(services.ctx.cache.clone(), limits)),
            tls: false,
            max_limit: limits.max_limit,
            origins: Arc::default(),
            read_limits: ReadLimits::default(),
            holds: Holds::default(),
        }
    }

    /// The same edge for a server that ends TLS itself.
    pub fn with_tls(mut self, tls: bool) -> Edge {
        self.tls = tls;
        self
    }

    /// No trusted proxy, the default limits and every website.
    pub fn standard(services: &Services) -> Edge {
        Edge::new(services, TrustedProxies::none(), ApiLimits::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// No test names the limits of a real server: those of `crates/server/tests/slow_clients.rs` set short ones.
    #[test]
    fn a_server_waits_30_seconds_and_the_docs_name_every_limit() {
        let thirty = Duration::from_secs(30);
        let limits = ReadLimits::default();
        assert_eq!((limits.headers, limits.body_pause), (thirty, thirty));
        assert_eq!(limits.answer_pause, thirty);
        let minute = Duration::from_secs(60);
        assert_eq!((limits.body, limits.answer), (minute, minute));
        assert_eq!(limits.answer_bytes_a_second, 32_768);
        let docs = include_str!("../../../../docs/connections.md");
        for (name, time) in [
            ("HEADERS_LIMIT", "30 seconds"),
            ("BODY_PAUSE_LIMIT", "30 seconds"),
            ("BODY_LIMIT", "60 seconds"),
            ("ANSWER_PAUSE_LIMIT", "30 seconds"),
            ("ANSWER_LIMIT", "60 seconds"),
            ("ANSWER_BYTES_A_SECOND", "32 KiB"),
        ] {
            let name = format!("`{name}`");
            let row = docs.lines().find(|l| l.contains(&name)).unwrap_or("");
            assert!(row.contains(time), "{name}: {row:?}");
        }
        // A proxy that is set up as an example shows lets go of an idle connection before Headla does (issue #1570).
        let install = include_str!("../../../../docs/install.md");
        for (page, text) in [("connections.md", docs), ("install.md", install)] {
            let examples: Vec<&str> = text.split("reverse_proxy 127.0.0.1:8800").skip(1).collect();
            assert!(!examples.is_empty(), "{page} has no example for Caddy");
            for example in examples {
                let block = example.split("```").next().unwrap_or("");
                let idle = block
                    .split("keepalive ")
                    .nth(1)
                    .and_then(|t| t.split('s').next());
                let idle = idle.and_then(|t| t.parse().ok()).map(Duration::from_secs);
                assert!(idle.is_some_and(|i| i < limits.headers), "{page}: {block}");
                // It also removes the header it does not write (issue #1858).
                assert!(
                    block.contains("\n        header_up -Forwarded\n"),
                    "{page}: {block}"
                );
            }
        }
        let nginx = docs.split("proxy_pass http://127.0.0.1:8800;").nth(1);
        let nginx = nginx.and_then(|t| t.split('}').next()).unwrap_or("");
        for header in [
            "X-Forwarded-For $remote_addr",
            "X-Forwarded-Proto $scheme",
            "Forwarded \"\"",
        ] {
            let line = format!("proxy_set_header {header};");
            assert!(nginx.contains(&line), "{line}: {nginx}");
        }
    }
}
