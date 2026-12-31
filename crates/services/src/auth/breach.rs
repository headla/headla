//! The optional check of a new password against a corpus of breached passwords, with the
//! Pwned Passwords range API (OWASP ASVS 5.0.0 V6.2.12; NIST SP 800-63B-4 section 3.1.1.2,
//! "Passwords obtained from previous breach corpuses"; OWASP Authentication Cheat Sheet, "Block
//! common and previously breached passwords").
//!
//! The k-anonymity way: the SHA-1 digest of the password is made here, only its first five hex
//! characters are sent, and the answer (every suffix that starts that way, with a count) is
//! searched here. The service never sees the password or its full digest. SHA-1 is only the
//! name this service gives passwords; nothing is protected with it.
//!
//! It is a setting that is **off** by default: until a person who may change settings turns it
//! on, no request leaves the server. When it is on, a service that does not answer in
//! [`TIMEOUT`], or answers wrongly, never stops a person from choosing a password: the check
//! fails open and says so in the log.

use async_trait::async_trait;
use sha1::{Digest, Sha1};
use std::time::Duration;

/// How long to wait for the range service before giving up (the check then fails open).
pub const TIMEOUT: Duration = Duration::from_secs(3);

/// Where the ranges come from: the real service (`headla` server crate) or a fake in tests.
#[async_trait]
pub trait RangeSource: Send + Sync {
    /// The body of the range for a five-character upper-case hex `prefix`: lines of
    /// `SUFFIX:COUNT` (35 characters of suffix), or what went wrong.
    async fn range(&self, prefix: &str) -> Result<String, String>;
}

/// No source: the check never finds anything (and never calls out). The default of a server
/// that was not given one.
#[derive(Debug)]
pub struct NoSource;

#[async_trait]
impl RangeSource for NoSource {
    async fn range(&self, _prefix: &str) -> Result<String, String> {
        Err("no breached-password source is set up".into())
    }
}

/// The SHA-1 digest of a password in upper-case hex (40 characters): the name the range service
/// knows a password by.
pub fn digest(password: &str) -> String {
    Sha1::digest(password.as_bytes())
        .iter()
        .map(|b| format!("{b:02X}"))
        .collect()
}

/// Does a range body list `suffix` with a count above zero? (The service pads its answers with
/// made-up suffixes of count 0 when asked to; those never count.)
fn listed(body: &str, suffix: &str) -> bool {
    body.lines().any(|line| {
        let Some((found, count)) = line.trim().split_once(':') else {
            return false;
        };
        found.eq_ignore_ascii_case(suffix) && count.trim().parse::<u64>().is_ok_and(|n| n > 0)
    })
}

/// Was `password` in a breach? Ok(false) is "not found", Err is "could not tell" (the caller
/// lets the password through and logs it).
pub async fn is_breached(source: &dyn RangeSource, password: &str) -> Result<bool, String> {
    is_breached_within(source, password, TIMEOUT).await
}

/// [`is_breached`] with another time limit.
pub async fn is_breached_within(
    source: &dyn RangeSource,
    password: &str,
    limit: Duration,
) -> Result<bool, String> {
    let full = digest(password);
    let (prefix, suffix) = full.split_at(5);
    match tokio::time::timeout(limit, source.range(prefix)).await {
        Ok(Ok(body)) => Ok(listed(&body, suffix)),
        Ok(Err(why)) => Err(why),
        Err(_) => Err(format!("no answer in {} ms", limit.as_millis())),
    }
}

#[cfg(test)]
#[path = "breach_tests.rs"]
mod tests;
