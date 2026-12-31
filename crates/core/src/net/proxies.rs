//! The client address behind a reverse proxy. A proxy that ends TLS in front of Headla makes
//! every connection come from its own address, so the real client is only in the headers it adds
//! (`X-Forwarded-For`, or `Forwarded` of RFC 7239). Anyone can send those headers, so they are
//! believed only when the connection comes from a proxy the operator listed
//! (`HEADLA_TRUSTED_PROXIES`), and then only up to the first address that is not a listed proxy,
//! read from the right. A proxy writes one of the two and passes the other one of the client on, so
//! only the one the operator names (`HEADLA_PROXY_HEADER`) is read, never both (OWASP ASVS 5.0.0 V4.1.3; RFC 7239, section 8.1: "cannot be relied upon to
//! be correct ... verify the correctness of proxies and whitelist them as trusted").
//!
//! Pure code: no sockets, no headers of a framework.

use super::cidr::Network;
use crate::items::told;
use std::borrow::Cow;
use std::net::IpAddr;

const FORWARDED: &str = "forwarded";
const X_FORWARDED_FOR: &str = "x-forwarded-for";
const X_FORWARDED_PROTO: &str = "x-forwarded-proto";

/// The header that the operator's proxy writes, the only one that is read (`HEADLA_PROXY_HEADER`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ProxyHeader {
    /// `X-Forwarded-For` for the address and `X-Forwarded-Proto` for the scheme.
    #[default]
    XForwardedFor,
    /// `Forwarded` (RFC 7239) for both.
    Forwarded,
}

impl ProxyHeader {
    /// The name of a header, in any case; blank is the default. Any other text is an error that shows it.
    pub fn parse(text: &str) -> Result<ProxyHeader, String> {
        match text.trim().to_ascii_lowercase().as_str() {
            "" | X_FORWARDED_FOR => Ok(ProxyHeader::XForwardedFor),
            FORWARDED => Ok(ProxyHeader::Forwarded),
            other => Err(format!(
                "\"{}\" is not {X_FORWARDED_FOR} or {FORWARDED}",
                told(other)
            )),
        }
    }
}

/// What the connection of a request and the header of a trusted proxy say about its client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Reported {
    /// The address of the client.
    pub client: IpAddr,
    /// Did the client reach a trusted proxy over HTTPS? From anyone else the headers are ignored, so a client cannot make
    /// Headla think a plain connection is secure (RFC 6797 section 7.1: the `Strict-Transport-Security` header must only go
    /// out over secure transport).
    pub https: bool,
    /// The name of a header that came from a trusted proxy and is not the one that is read.
    pub ignored: Option<&'static str>,
}

/// A list of trusted proxy addresses and ranges. Empty (the default) trusts nobody, so the
/// headers are ignored and the client is the peer of the connection.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrustedProxies {
    nets: Vec<Network>,
    header: ProxyHeader,
}

/// An address with IPv4-mapped IPv6 (`::ffff:10.0.0.1`) turned into plain IPv4.
fn canonical(ip: IpAddr) -> IpAddr {
    ip.to_canonical()
}

/// The address in one node of a forwarding header (`192.0.2.43`, `192.0.2.43:47011`,
/// `"[2001:db8::17]:4711"`), or None for `unknown` and obfuscated nodes (RFC 7239, section 6).
fn node(text: &str) -> Option<IpAddr> {
    let t = text.trim().trim_matches('"').trim();
    let host = if let Some(rest) = t.strip_prefix('[') {
        rest.split_once(']')?.0
    } else if t.matches(':').count() == 1 {
        t.split_once(':')?.0
    } else {
        t
    };
    host.parse::<IpAddr>().ok().map(canonical)
}

/// The `for` nodes of `Forwarded` header lines, left to right (None for a node that is no address).
fn forwarded_chain(lines: &[Cow<'_, str>]) -> Vec<Option<IpAddr>> {
    lines
        .iter()
        .flat_map(|l| l.split(','))
        .map(|element| {
            element.split(';').find_map(|pair| {
                let (name, value) = pair.split_once('=')?;
                name.trim()
                    .eq_ignore_ascii_case("for")
                    .then(|| node(value))
                    .flatten()
            })
        })
        .collect()
}

/// The entries of `X-Forwarded-For` header lines, left to right.
fn x_forwarded_chain(lines: &[Cow<'_, str>]) -> Vec<Option<IpAddr>> {
    lines.iter().flat_map(|l| l.split(',')).map(node).collect()
}

impl TrustedProxies {
    /// No proxy is trusted.
    pub fn none() -> TrustedProxies {
        TrustedProxies::default()
    }

    /// A list of addresses and CIDR ranges separated by commas or spaces
    /// (`10.0.0.0/8, 192.168.1.5, fd00::/8`). An entry that is not one is an error that names it.
    pub fn parse(text: &str) -> Result<TrustedProxies, String> {
        let nets = text
            .split(|c: char| c == ',' || c.is_whitespace())
            .filter(|e| !e.is_empty())
            .map(Network::parse)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(TrustedProxies {
            nets,
            header: ProxyHeader::default(),
        })
    }

    /// The same proxies, which write `header`.
    pub fn reading(self, header: ProxyHeader) -> TrustedProxies {
        TrustedProxies { header, ..self }
    }

    pub fn is_empty(&self) -> bool {
        self.nets.is_empty()
    }

    /// What a server says when it starts with these proxies and without TLS of its own (`tls` false): a proxy in front that
    /// is not listed makes every client the proxy's address, for the rate limits, the sessions list and the log (issue #627).
    pub fn start_warning(&self, tls: bool) -> Option<&'static str> {
        (self.is_empty() && !tls).then_some(
            "No trusted proxy is set. If a reverse proxy sends requests to Headla, list its address in HEADLA_TRUSTED_PROXIES: \
             until then every client counts as the proxy's address for the rate limits, the sessions list and the activity log.",
        )
    }

    /// Is `ip` one of the listed proxies?
    pub fn trusts(&self, ip: IpAddr) -> bool {
        self.nets.iter().any(|net| net.contains(ip))
    }

    /// What a request that came over a connection from `peer` says about its client; `lines` gives the lines of the header of a
    /// name. This is the only reader of these headers. From an untrusted peer they are ignored. From a trusted proxy only the
    /// one that the operator named is read.
    pub fn reported<'a>(
        &self,
        peer: IpAddr,
        lines: impl Fn(&str) -> Vec<Cow<'a, str>>,
    ) -> Reported {
        let peer = canonical(peer);
        if !self.trusts(peer) {
            return Reported {
                client: peer,
                https: false,
                ignored: None,
            };
        }
        let (chain, proto, others) = match self.header {
            ProxyHeader::XForwardedFor => (
                x_forwarded_chain(&lines(X_FORWARDED_FOR)),
                x_forwarded_proto(&lines(X_FORWARDED_PROTO)),
                &[FORWARDED][..],
            ),
            ProxyHeader::Forwarded => {
                let own = lines(FORWARDED);
                let others = &[X_FORWARDED_FOR, X_FORWARDED_PROTO][..];
                (forwarded_chain(&own), forwarded_proto(&own), others)
            }
        };
        let ignored = others.iter().find(|name| !lines(name).is_empty());
        Reported {
            client: self.client_in(&chain).unwrap_or(peer),
            https: proto.as_deref() == Some("https"),
            ignored: ignored.copied(),
        }
    }

    /// The client in the `chain` that a trusted proxy sent, read from the right: every address that is a trusted proxy is passed,
    /// the first that is not is the client (the leftmost entry when all are proxies). A node that is no address (`unknown`, an
    /// obfuscated name) stops the search at the proxy before it. None when the chain names no address on the right.
    fn client_in(&self, chain: &[Option<IpAddr>]) -> Option<IpAddr> {
        let mut current = None;
        for entry in chain.iter().rev() {
            let Some(ip) = *entry else { break };
            current = Some(ip);
            if !self.trusts(ip) {
                break;
            }
        }
        current
    }
}

/// The scheme the last proxy says the client used, in lower case: the `proto` of the last element of the `Forwarded` lines
/// (RFC 7239 section 5.4).
fn forwarded_proto(lines: &[Cow<'_, str>]) -> Option<String> {
    let element = lines.iter().flat_map(|l| l.split(',')).next_back()?;
    element.split(';').find_map(|pair| {
        let (name, value) = pair.split_once('=')?;
        name.trim()
            .eq_ignore_ascii_case("proto")
            .then(|| value.trim().trim_matches('"').to_ascii_lowercase())
    })
}

/// The same from `X-Forwarded-Proto` lines: the last value.
fn x_forwarded_proto(lines: &[Cow<'_, str>]) -> Option<String> {
    let value = lines.iter().flat_map(|l| l.split(',')).next_back()?;
    Some(value.trim().to_ascii_lowercase())
}

#[cfg(test)]
#[path = "proxies_tests.rs"]
mod tests;
