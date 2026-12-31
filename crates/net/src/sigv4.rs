//! AWS Signature Version 4 (issue #290), the signature an S3-compatible store (S3, MinIO, R2) wants on every request: a canonical
//! request (method, path, sorted query, sorted lower-case headers, the hash of the body), a string to sign with the date and the scope,
//! and HMAC-SHA256 under a key derived from the secret, the date, the region and the service (Amazon S3 API Reference, "Authenticating
//! Requests: Using the Authorization Header"). Written with the HMAC of `sign` and `sha2`, which are here already; the tests are the
//! vectors of the AWS documentation. The secret is used and never kept or written anywhere.

use crate::sign::{hex, hmac_sha256};
use headla_core::time::stamp::stamp_of;
use sha2::{Digest, Sha256};

/// The service the requests are for.
const SERVICE: &str = "s3";
/// The name of the algorithm, as it opens the string to sign and the header.
const ALGORITHM: &str = "AWS4-HMAC-SHA256";

/// The keys and the region a request is signed for.
#[derive(Clone, Copy)]
pub struct Keys<'a> {
    pub access_key: &'a str,
    pub secret_key: &'a str,
    pub region: &'a str,
}

impl std::fmt::Debug for Keys<'_> {
    /// The access key and the region; never the secret.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Keys")
            .field("access_key", &self.access_key)
            .field("region", &self.region)
            .finish_non_exhaustive()
    }
}

/// The parts of a request that are signed: `path` is already encoded (each segment with [`uri_encode`]), the query pairs are not,
/// and every header is signed (the names in lower case; `host`, `x-amz-date` and `x-amz-content-sha256` among them).
#[derive(Debug)]
pub struct Request<'a> {
    pub method: &'a str,
    pub path: &'a str,
    pub query: &'a [(String, String)],
    pub headers: &'a [(String, String)],
    /// [`sha256_hex`] of the body (the same value as the `x-amz-content-sha256` header).
    pub payload_hash: &'a str,
}

/// The `Authorization` header of `request` sent at `amz_date` ([`amz_date`]).
pub fn authorization(keys: &Keys<'_>, amz_date: &str, request: &Request<'_>) -> String {
    let day = amz_date.get(..8).unwrap_or_default();
    let scope = format!("{day}/{}/{SERVICE}/aws4_request", keys.region);
    let (canonical, signed) = canonical_request(request);
    let to_sign = format!(
        "{ALGORITHM}\n{amz_date}\n{scope}\n{}",
        sha256_hex(canonical.as_bytes())
    );
    let signature = hex(&hmac_sha256(
        &signing_key(keys.secret_key, day, keys.region),
        to_sign.as_bytes(),
    ));
    format!(
        "{ALGORITHM} Credential={}/{scope}, SignedHeaders={signed}, Signature={signature}",
        keys.access_key
    )
}

/// The canonical request and the list of the signed headers (`host;x-amz-date`).
pub fn canonical_request(request: &Request<'_>) -> (String, String) {
    let mut query: Vec<(String, String)> = request
        .query
        .iter()
        .map(|(k, v)| (uri_encode(k, true), uri_encode(v, true)))
        .collect();
    query.sort();
    let query: Vec<String> = query.iter().map(|(k, v)| format!("{k}={v}")).collect();
    let mut headers: Vec<(String, String)> = request
        .headers
        .iter()
        .map(|(k, v)| (k.to_ascii_lowercase(), v.trim().to_string()))
        .collect();
    headers.sort();
    let lines: String = headers.iter().map(|(k, v)| format!("{k}:{v}\n")).collect();
    let signed = headers
        .iter()
        .map(|(k, _)| k.as_str())
        .collect::<Vec<_>>()
        .join(";");
    let canonical = format!(
        "{}\n{}\n{}\n{lines}\n{signed}\n{}",
        request.method,
        request.path,
        query.join("&"),
        request.payload_hash
    );
    (canonical, signed)
}

/// The key of one day, region and service: four HMACs, starting from `AWS4` and the secret.
fn signing_key(secret: &str, day: &str, region: &str) -> [u8; 32] {
    let date = hmac_sha256(format!("AWS4{secret}").as_bytes(), day.as_bytes());
    let region = hmac_sha256(&date, region.as_bytes());
    let service = hmac_sha256(&region, SERVICE.as_bytes());
    hmac_sha256(&service, b"aws4_request")
}

/// SHA-256 of `bytes` in lower-case hexadecimal.
pub fn sha256_hex(bytes: &[u8]) -> String {
    hex(&Sha256::digest(bytes))
}

/// `text` with every byte but the unreserved ones (`A-Z a-z 0-9 - _ . ~`) written as `%XX`; `/` too when `slash` is true (a query
/// value), not in a path.
pub fn uri_encode(text: &str, slash: bool) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        let keep = byte.is_ascii_alphanumeric()
            || matches!(byte, b'-' | b'_' | b'.' | b'~')
            || (byte == b'/' && !slash);
        if keep {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

/// The time of the `x-amz-date` header for `secs` since 1970: `20130524T000000Z`.
pub fn amz_date(secs: i64) -> String {
    let t = stamp_of(secs);
    format!(
        "{:04}{:02}{:02}T{:02}{:02}{:02}Z",
        t.year, t.month, t.day, t.hour, t.minute, t.second
    )
}

#[cfg(test)]
#[path = "sigv4_tests.rs"]
mod tests;
