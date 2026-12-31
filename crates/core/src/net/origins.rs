//! The websites that may read the API from a browser (`HEADLA_ALLOWED_ORIGINS`; OWASP ASVS 5.0.0 V3.4.2: the
//! `Access-Control-Allow-Origin` value is fixed or checked against an allowlist). A website is named by its origin: the
//! scheme, the host and the port (RFC 6454). Without a list every website may read what the public role may read.
//!
//! Pure code: it reads text, it knows no header of a framework.

use std::net::{Ipv4Addr, Ipv6Addr};

/// The websites whose pages may read an answer.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum AllowedOrigins {
    /// Every website (the default).
    #[default]
    Every,
    /// Only these origins, written as a browser writes them; an empty list is no website at all.
    Listed(Vec<String>),
}

impl AllowedOrigins {
    /// Nothing is every website, `none` is no website, and anything else is a list of origins separated by commas
    /// (`https://www.example.com, http://localhost:3000`). An entry that is not an origin is an error that names it.
    pub fn parse(text: &str) -> Result<AllowedOrigins, String> {
        let text = text.trim();
        if text.is_empty() {
            return Ok(AllowedOrigins::Every);
        }
        if text.eq_ignore_ascii_case("none") {
            return Ok(AllowedOrigins::Listed(vec![]));
        }
        text.split(',')
            .map(|entry| {
                let entry = entry.trim();
                origin(entry).map_err(|why| {
                    format!("\"{entry}\" {why}. Write each website as in https://www.example.com, separated by commas, or `none` alone")
                })
            })
            .collect::<Result<Vec<_>, _>>()
            .map(AllowedOrigins::Listed)
    }
}

/// One origin as a browser sends it (small letters, no default port), or what is wrong with the entry.
fn origin(entry: &str) -> Result<String, &'static str> {
    let entry = entry.to_ascii_lowercase();
    let (scheme, rest) = entry.split_once("://").ok_or("has no scheme")?;
    let default_port = match scheme {
        "https" => 443,
        "http" => 80,
        _ => return Err("does not start with https:// or http://"),
    };
    if rest.contains(['/', '?', '#']) {
        return Err("has a path");
    }
    let (host, port) = host_and_port(rest)?;
    match port {
        Some(port) if port != default_port => Ok(format!("{scheme}://{host}:{port}")),
        _ => Ok(format!("{scheme}://{host}")),
    }
}

/// The host and the port after the scheme; an IPv6 address stands in brackets.
pub(super) fn host_and_port(rest: &str) -> Result<(String, Option<u16>), &'static str> {
    const NO_HOST: &str =
        "has no host name a browser sends (letters, digits, dots and hyphens; an international name in its xn-- form)";
    const NOT_IPV4: &str =
        "is not an IPv4 address: it needs four numbers from 0 to 255 without leading zeros, as in 10.0.0.5";
    let (host, port) = match rest.strip_prefix('[') {
        Some(v6) => {
            let (address, port) = v6.split_once(']').ok_or(NO_HOST)?;
            let address: Ipv6Addr = address.parse().map_err(|_| NO_HOST)?;
            (format!("[{}]", as_a_browser_writes(address)), port)
        }
        None => {
            let (name, port) = rest.split_at(rest.find(':').unwrap_or(rest.len()));
            let known = |c: char| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_');
            if name.is_empty() || !name.chars().all(known) {
                return Err(NO_HOST);
            }
            if !ipv4_if_numeric(name) {
                return Err(NOT_IPV4);
            }
            (name.to_string(), port)
        }
    };
    if port.is_empty() {
        return Ok((host, None));
    }
    let digits = port
        .strip_prefix(':')
        .filter(|p| p.chars().all(|c| c.is_ascii_digit()));
    match digits.and_then(|p| p.parse().ok()) {
        Some(port) => Ok((host, Some(port))),
        None => Err("has a port that is not a number up to 65535"),
    }
}

/// A host whose last label is a number (decimal, or `0x` and hex digits) is an IPv4 address to a browser, which sends
/// only the canonical form (`10.0.0.5`, no trailing dot) or refuses the URL; so such a host has to parse as one.
fn ipv4_if_numeric(name: &str) -> bool {
    // The URL standard drops one empty last label before it looks for a number.
    let trimmed = name.strip_suffix('.').unwrap_or(name);
    let last = trimmed.rsplit('.').next().unwrap_or(trimmed);
    let decimal = !last.is_empty() && last.chars().all(|c| c.is_ascii_digit());
    let hex = last
        .strip_prefix("0x")
        .is_some_and(|digits| digits.chars().all(|c| c.is_ascii_hexdigit()));
    !(decimal || hex) || name.parse::<Ipv4Addr>().is_ok()
}

/// The address in the form of the URL standard, which has no dotted IPv4 part as `Display` writes one (`::ffff:10.0.0.5`).
fn as_a_browser_writes(address: Ipv6Addr) -> String {
    match address.to_ipv4_mapped() {
        Some(_) => {
            let [.., high, low] = address.segments();
            format!("::ffff:{high:x}:{low:x}")
        }
        None => address.to_string(),
    }
}

#[cfg(test)]
#[path = "origins_tests.rs"]
mod tests;
