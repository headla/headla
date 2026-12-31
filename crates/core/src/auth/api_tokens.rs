//! API tokens for apps and scripts: the model the list shows, the rules for a
//! new token and a constant-time comparison for the stored digest. The secret
//! itself is never part of the model; it is shown once, when the token is made.

use crate::error::{ApiError, ApiResult};
use crate::time::{parse_rfc3339, utc_text};
use serde::{Deserialize, Serialize};

/// Every secret starts with this, so a leaked one is easy to recognise and a
/// bearer token is told apart from a JWT without decoding it.
pub const TOKEN_PREFIX: &str = "hla_";
/// How many leading characters of the secret the list shows.
pub const SHOWN_PREFIX_LEN: usize = 8;
/// Longest token name accepted.
pub const MAX_TOKEN_NAME_LEN: usize = 80;

/// One token as listed (never the secret).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct ApiToken {
    pub id: String,
    pub name: String,
    /// The role whose grants and row policies the token's requests run under.
    pub role: String,
    /// The first characters of the secret, to tell tokens apart.
    pub prefix: String,
    pub created: String,
    /// The moment the token ends, in UTC (`2027-12-31T17:29:59Z`); at that moment it is already over (None = never expires).
    #[serde(default)]
    pub expires: Option<String>,
    /// When the token was last used (None = never).
    #[serde(default)]
    pub last_used: Option<String>,
    /// `active`, `expired` or `revoked`.
    pub status: String,
}

/// A stored token with the digest of its secret, for checking a presented secret.
#[derive(Clone)]
pub struct StoredToken {
    pub token: ApiToken,
    pub hash: String,
    /// The person who made the token (None when no person did): its writes are recorded under them (issue #742).
    pub person: Option<String>,
}

impl std::fmt::Debug for StoredToken {
    /// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("StoredToken")
            .field("token", &self.token)
            .field("hash", &"[redacted]")
            .field("person", &self.person)
            .finish()
    }
}

/// Does `secret` look like one of ours (cheap check before touching the database)?
pub fn looks_like_token(secret: &str) -> bool {
    secret.starts_with(TOKEN_PREFIX) && secret.len() > TOKEN_PREFIX.len()
}

/// Compare two byte strings in the same time whatever they hold (and whatever
/// the position of the first difference), so timing tells nothing about a digest.
pub fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    let mut diff = a.len() ^ b.len();
    for i in 0..a.len().max(b.len()) {
        let x = a.get(i).copied().unwrap_or(0);
        let y = b.get(i).copied().unwrap_or(0);
        diff |= usize::from(x ^ y);
    }
    diff == 0
}

/// A token's name: trimmed, not empty, not too long.
pub fn check_token_name(name: &str) -> ApiResult<String> {
    let name = name.trim();
    if name.is_empty() {
        return Err(ApiError::field("name", "A token needs a name."));
    }
    if name.chars().count() > MAX_TOKEN_NAME_LEN {
        return Err(ApiError::field(
            "name",
            format!("The name can have at most {MAX_TOKEN_NAME_LEN} characters."),
        ));
    }
    Ok(name.to_string())
}

/// The moment a token ends, given as an RFC 3339 time with an offset and answered in UTC. It has to be after `now` (seconds since 1970).
/// A plain day is refused: whose day it is would be a guess (issue #1384). None or an empty text means the token never expires.
pub fn check_expiry(expires: Option<&str>, now: i64) -> ApiResult<Option<String>> {
    let Some(text) = expires.map(str::trim).filter(|d| !d.is_empty()) else {
        return Ok(None);
    };
    let Some(end) = parse_rfc3339(text) else {
        return Err(ApiError::field(
            "expires",
            "Use an exact time with seconds and an offset from UTC, such as 2027-12-31T23:59:59+06:30 or 2027-12-31T17:29:59Z.",
        ));
    };
    if end.div_euclid(1_000_000) <= now {
        return Err(ApiError::field(
            "expires",
            "The end of a token can't be in the past.",
        ));
    }
    Ok(Some(utc_text(end)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_constant_time_compare_is_equality() {
        assert!(constant_time_eq(b"abc", b"abc"));
        assert!(constant_time_eq(b"", b""));
        assert!(!constant_time_eq(b"abc", b"abd"));
        assert!(!constant_time_eq(b"abc", b"abcd"));
        assert!(!constant_time_eq(b"abcd", b"abc"));
        assert!(!constant_time_eq(b"", b"a"));
    }

    #[test]
    fn secrets_are_recognised_by_their_prefix() {
        assert!(looks_like_token("hla_0123"));
        assert!(!looks_like_token("hla_"));
        assert!(!looks_like_token("a.b.c"));
    }

    #[test]
    fn names_are_trimmed_and_limited() {
        assert_eq!(check_token_name("  CI  ").ok().as_deref(), Some("CI"));
        assert!(check_token_name("   ").is_err());
        assert!(check_token_name(&"x".repeat(81)).is_err());
        assert!(check_token_name(&"x".repeat(80)).is_ok());
    }

    #[test]
    fn the_end_is_an_exact_moment_after_now() {
        // 2023-11-14T22:13:20Z.
        let now = 1_700_000_000;
        let end = |text: &str| check_expiry(Some(text), now).ok();
        assert_eq!(check_expiry(None, now).ok(), Some(None));
        assert_eq!(end(" "), Some(None));
        assert_eq!(
            end(" 2023-11-15T04:43:21+06:30 "),
            Some(Some("2023-11-14T22:13:21Z".into()))
        );
        assert_eq!(end("2023-11-14T22:13:20Z"), None, "now is already over");
        assert_eq!(end("2023-11-14T22:13:20.9Z"), None, "to the second");
        assert_eq!(end("2023-11-13T22:13:20Z"), None);
        for unclear in ["2999-12-31", "2999-12-31T10:00:00", "tomorrow"] {
            let said = check_expiry(Some(unclear), now).unwrap_err().to_string();
            assert!(said.contains("2027-12-31T23:59:59+06:30"), "{said}");
        }
    }
}
