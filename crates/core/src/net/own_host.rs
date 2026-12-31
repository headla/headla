//! Which host names can be the server's own (issue #1891). A page of `http://evil.example` can point its name at this server after it was
//! loaded (DNS rebinding), and the browser then calls its requests same-origin. Nobody can point an IP address or `localhost` elsewhere, and
//! the public address is the operator's own word; every other name proves nothing. Pure code: it reads text, it asks no name server.

use super::origins::host_and_port;
use super::transport::host_of;
use std::net::Ipv4Addr;

/// Whether `host`, the `Host` header of a request, can be a name of the server whose public address is `public_url`: an IP address,
/// `localhost`, or the host of `public_url`, each with any port. A text that names no host is none.
pub fn is_own_host(host: &str, public_url: &str) -> bool {
    let Ok((name, _)) = host_and_port(&host.to_ascii_lowercase()) else {
        return false;
    };
    // Only an IPv6 address stands in brackets, and `host_and_port` has read it.
    name.starts_with('[')
        || name.parse::<Ipv4Addr>().is_ok()
        || name == "localhost"
        || name.eq_ignore_ascii_case(&host_of(public_url))
}

#[cfg(test)]
#[path = "own_host_tests.rs"]
mod tests;
