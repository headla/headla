//! The address of the client of a request: the peer of the connection, or, behind a trusted
//! reverse proxy, the client that proxy reports (see [`headla_core::TrustedProxies`]). It is used
//! for the rate limits, the activity list and the sessions list. The scheme the client used comes from the same place, for HSTS.
//!
//! [`Edge::reported`] is the one way to it: a header that a proxy writes is read nowhere else (`crates/arch/tests/proxy_headers.rs`).

use crate::http::edge::Edge;
use axum::extract::ConnectInfo;
use axum::http::{Extensions, HeaderMap};
use headla_core::{Reported, TrustedProxies};
use std::borrow::Cow;
use std::net::{IpAddr, SocketAddr};
use std::sync::atomic::{AtomicBool, Ordering};

/// The text of every line of the header `name`. Bytes that are no text become the replacement character and the line stays: a
/// proxy adds the client's address to the line that the client sent, so a line left out would hide that address.
pub fn header_lines<'a>(headers: &'a HeaderMap, name: &str) -> Vec<Cow<'a, str>> {
    headers
        .get_all(name)
        .iter()
        .map(|v| String::from_utf8_lossy(v.as_bytes()))
        .collect()
}

/// What the request says about its client, None when the connection has no peer address (a request made without a
/// socket, as the tests do).
fn reported(
    headers: &HeaderMap,
    extensions: &Extensions,
    proxies: &TrustedProxies,
) -> Option<Reported> {
    let peer = extensions.get::<ConnectInfo<SocketAddr>>()?.0.ip();
    Some(proxies.reported(peer, |name| header_lines(headers, name)))
}

/// Whether the log has said since the start that a trusted proxy sends a header that is not read. One line is enough: a visitor
/// can send the header with every request.
#[derive(Debug, Default)]
pub struct ToldOnce(AtomicBool);

impl ToldOnce {
    /// `ignored` the first time there is one.
    fn first(&self, ignored: Option<&'static str>) -> Option<&'static str> {
        ignored.filter(|_| !self.0.swap(true, Ordering::Relaxed))
    }
}

impl Edge {
    /// The client of a request and the scheme it used, None when the connection has no peer address.
    pub fn reported(&self, headers: &HeaderMap, extensions: &Extensions) -> Option<Reported> {
        let reported = reported(headers, extensions, &self.proxies)?;
        if let Some(header) = self.told.first(reported.ignored) {
            tracing::warn!(
                event = "proxy_header_ignored",
                header,
                "A trusted proxy passed on a header that Headla does not read. If the proxy writes it, name it in \
                 HEADLA_PROXY_HEADER; if not, it came from a client, and the proxy should remove it."
            );
        }
        Some(reported)
    }

    /// The address of the client.
    pub fn client_address(&self, headers: &HeaderMap, extensions: &Extensions) -> Option<IpAddr> {
        self.reported(headers, extensions).map(|r| r.client)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::http::{HeaderName, HeaderValue};
    use headla_core::ProxyHeader;

    fn request(peer: &str, headers: &[(&str, &str)]) -> (HeaderMap, Extensions) {
        let mut h = HeaderMap::new();
        for (k, v) in headers {
            if let (Ok(k), Ok(v)) = (
                HeaderName::from_bytes(k.as_bytes()),
                HeaderValue::from_str(v),
            ) {
                h.append(k, v);
            }
        }
        let mut e = Extensions::new();
        if let Ok(addr) = peer.parse::<SocketAddr>() {
            e.insert(ConnectInfo(addr));
        }
        (h, e)
    }

    fn proxies(list: &str) -> TrustedProxies {
        TrustedProxies::parse(list).unwrap_or_default()
    }

    fn client_address(h: &HeaderMap, e: &Extensions, proxies: &TrustedProxies) -> Option<IpAddr> {
        reported(h, e, proxies).map(|r| r.client)
    }

    #[test]
    fn a_forwarded_address_sent_by_a_peer_that_is_not_trusted_is_not_believed() {
        // ASVS 5.0.0 V4.1.3: headers an intermediary sets cannot be overridden by the client.
        let (h, e) = request(
            "203.0.113.50:4000",
            &[
                ("x-forwarded-for", "1.2.3.4"),
                ("x-real-ip", "1.2.3.4"),
                ("forwarded", "for=1.2.3.4"),
            ],
        );
        let peer = "203.0.113.50".parse().ok();
        assert_eq!(client_address(&h, &e, &TrustedProxies::none()), peer);
        assert_eq!(client_address(&h, &e, &proxies("10.0.0.0/8")), peer);
    }

    #[test]
    fn a_trusted_proxy_tells_the_client_address() {
        let (h, e) = request(
            "10.0.0.7:4000",
            &[("x-forwarded-for", "9.9.9.9, 198.51.100.2")],
        );
        assert_eq!(
            client_address(&h, &e, &proxies("10.0.0.0/8")),
            "198.51.100.2".parse().ok()
        );
        let (h, e) = request(
            "10.0.0.7:4000",
            &[("forwarded", "for=192.0.2.60;proto=https")],
        );
        assert_eq!(
            client_address(&h, &e, &proxies("10.0.0.7").reading(ProxyHeader::Forwarded)),
            "192.0.2.60".parse().ok()
        );
    }

    /// Issue #1858. Closest test: the log of `a_spoofed_forwarded_header_from_an_untrusted_peer_is_ignored_and_a_trusted_proxys_is_used`
    /// in `crates/server/tests/edge.rs`; the mutation run of this crate runs its own tests only.
    #[test]
    fn a_header_that_is_not_read_is_told_once() {
        let told = ToldOnce::default();
        assert_eq!(told.first(None), None);
        assert_eq!(told.first(Some("forwarded")), Some("forwarded"));
        assert_eq!(told.first(Some("forwarded")), None);
        assert_eq!(told.first(None), None);
    }

    /// The client behind the proxy 10.0.0.7 that sent the `lines` of `header`.
    fn client_of(header: ProxyHeader, name: &'static str, lines: &[&[u8]]) -> Option<IpAddr> {
        let (mut h, e) = request("10.0.0.7:4000", &[]);
        for line in lines {
            h.append(name, HeaderValue::from_bytes(line).expect("a header value"));
        }
        client_address(&h, &e, &proxies("10.0.0.0/8").reading(header))
    }

    /// Issues #1929 and #1901. Closest test: `a_trusted_proxy_tells_the_client_address`; here the client sent bytes that are no text.
    #[test]
    fn bytes_that_are_no_text_do_not_hide_the_address_the_proxy_added() {
        let client = "198.51.100.7".parse().ok();
        let x = |lines: &[&[u8]]| client_of(ProxyHeader::XForwardedFor, "x-forwarded-for", lines);
        assert_eq!(x(&[b"\xff, 198.51.100.7"]), client);
        assert_eq!(x(&["\u{e9}, 198.51.100.7".as_bytes()]), client);
        // A forged line of its own before the line that the proxy completed.
        assert_eq!(x(&[b"1.2.3.4", b"\xff, 198.51.100.7"]), client);
        // The last entry names nobody: the client is the proxy, never the entry before it.
        assert_eq!(x(&[b"1.2.3.4", b"\xff"]), "10.0.0.7".parse().ok());
        // The same in `Forwarded`, and with a quote that the client opened and never closed.
        for line in [
            &b"for=\xff, for=198.51.100.7"[..],
            b"for=\"\xff, for=198.51.100.7",
        ] {
            let lines = [&b"for=1.2.3.4"[..], line];
            assert_eq!(
                client_of(ProxyHeader::Forwarded, "forwarded", &lines),
                client
            );
        }
    }

    #[test]
    fn without_a_peer_there_is_no_address() {
        let (h, e) = request("", &[("x-forwarded-for", "1.2.3.4")]);
        assert_eq!(client_address(&h, &e, &proxies("10.0.0.0/8")), None);
    }
}
