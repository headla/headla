//! The settings and the address of an S3-compatible store (issue #290): the endpoint checked to be a scheme, a host and a port and nothing more, the
//! bucket checked to be a name a host can carry, the prefix of the objects, and the query of a request. An endpoint can carry a user and a password
//! (`https://key:secret@host`), so a refusal names the host at most, never the value as it was given.

use headla_core::transport::host_of;
use headla_net::sigv4::uri_encode;

/// Where the store is and the keys to it.
#[derive(Clone, PartialEq, Eq)]
pub struct S3Settings {
    /// `https://s3.eu-central-1.amazonaws.com`, `http://127.0.0.1:9000`: scheme, host and port, nothing else.
    pub endpoint: String,
    pub bucket: String,
    /// What the name of every object starts with, as [`prefix_of`] gives it.
    pub prefix: String,
    pub region: String,
    pub access_key: String,
    pub secret_key: String,
    /// The most bytes of an upload now; files kept before may be larger.
    pub max_bytes: u64,
}

impl std::fmt::Debug for S3Settings {
    /// Everything but the secret.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("S3Settings")
            .field("endpoint", &self.endpoint)
            .field("bucket", &self.bucket)
            .field("prefix", &self.prefix)
            .field("region", &self.region)
            .field("access_key", &self.access_key)
            .field("max_bytes", &self.max_bytes)
            .finish_non_exhaustive()
    }
}

/// The scheme and the host (with its port) of an endpoint that is nothing more, or why it is not (without the endpoint itself).
pub(super) fn split_endpoint(endpoint: &str) -> Result<(String, String), String> {
    let endpoint = endpoint.trim().trim_end_matches('/');
    let (scheme, host) = endpoint
        .split_once("://")
        .filter(|(s, _)| matches!(s.to_ascii_lowercase().as_str(), "http" | "https"))
        .ok_or_else(|| "the address does not start with http:// or https://".to_string())?;
    let plain = !host.is_empty() && !host.contains(['/', '?', '#', '@', ' ']);
    if !plain {
        return Err(format!(
            "the address of {:?} is not just a scheme, a host and a port (no path, no query, no user)",
            host_of(endpoint)
        ));
    }
    Ok((scheme.to_ascii_lowercase(), host.to_ascii_lowercase()))
}

/// Why `bucket` is not a name a host can carry (3 to 63 lower-case letters, digits, dots and hyphens, labels that start and end with a
/// letter or a digit, not an IP address), or nothing.
pub(super) fn bucket_fault(bucket: &str) -> Option<String> {
    let label_ok = |label: &str| {
        let alnum =
            |c: Option<char>| c.is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit());
        alnum(label.chars().next())
            && alnum(label.chars().last())
            && label
                .chars()
                .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
    };
    let fits = (3..=63).contains(&bucket.len()) && bucket.split('.').all(label_ok);
    let address = bucket.parse::<std::net::Ipv4Addr>().is_ok();
    (!fits || address).then(|| {
        format!("the bucket {bucket:?} is not 3 to 63 lower-case letters, digits, dots and hyphens that a host name can carry")
    })
}

/// The most characters of a prefix, so a name (at most 1024 bytes in a store) always has room for the key.
const MOST_PREFIX: usize = 200;

/// The prefix `text` names, with the `/` at its end that keeps `one/` apart from `one-more/`; or why it is none.
pub fn prefix_of(text: &str) -> Result<String, String> {
    let folders = text.strip_suffix('/').unwrap_or(text);
    let plain = |c: char| c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.');
    let folder = |f: &str| !matches!(f, "" | "." | "..") && f.chars().all(plain);
    if folders.len() > MOST_PREFIX || !folders.split('/').all(folder) {
        return Err(format!(
            "it is not at most {MOST_PREFIX} letters, digits, dots, hyphens and underscores, in parts divided by one `/` (`headla/`, \
             `sites/shop/`)"
        ));
    }
    Ok(format!("{folders}/"))
}

/// The query of a request, each name and value encoded.
pub(super) fn query_text(query: &[(String, String)]) -> String {
    let pairs: Vec<String> = query
        .iter()
        .map(|(k, v)| format!("{}={}", uri_encode(k, true), uri_encode(v, true)))
        .collect();
    pairs.join("&")
}
