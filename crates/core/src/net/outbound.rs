//! Which machines Headla calls: the rule about the IP that a call to another server would go to (OWASP ASVS 5.0.0 V1.3.6). The form
//! of a webhook, the outbound client (`headla-net`) and the mail transport (`headla-mail`) all ask here, so an address that is typed in
//! and one that a host name leads to are judged alike.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

/// Where some hosting companies hand out the keys of a server outside the link-local network.
const KEYS_V4: Ipv4Addr = Ipv4Addr::new(100, 100, 100, 200);
/// The same over IPv6.
const KEYS_V6: Ipv6Addr = Ipv6Addr::new(0xfd00, 0xec2, 0, 0, 0, 0, 0, 0x254);

/// Is `ip` one that Headla never calls: no machine at all (`0.0.0.0`, `::`, which reach this machine), a link-local address (where cloud
/// machines get their keys, `169.254.169.254`), one of the single addresses outside that network that do the same, or a multicast one? An
/// IPv6 address that carries an IPv4 address ([`carried`]) counts as the IPv4 address too.
/// This machine (`127.0.0.1`) and private networks may be called: a receiver there is a normal case.
pub fn is_unsuitable_ip(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(v4) => is_unsuitable_v4(v4),
        IpAddr::V6(v6) => {
            v6.is_unicast_link_local()
                || v6.is_multicast()
                || v6 == KEYS_V6
                || carried(v6).is_some_and(is_unsuitable_v4)
        }
    }
}

fn is_unsuitable_v4(v4: Ipv4Addr) -> bool {
    v4.is_unspecified() || v4.is_link_local() || v4.is_multicast() || v4 == KEYS_V4
}

/// The IPv4 address that a gateway or the operating system may take out of `v6`: NAT64 (`64:ff9b::/96`, RFC 6052 section 2.1), 6to4
/// (`2002::/16`, RFC 3056 section 2) and the old IPv4-compatible form (`::/96`, RFC 4291 section 2.5.5.1), which holds `::` as `0.0.0.0`.
fn carried(v6: Ipv6Addr) -> Option<Ipv4Addr> {
    match v6.segments() {
        [0x64, 0xff9b, 0, 0, 0, 0, high, low]
        | [0x2002, high, low, ..]
        | [0, 0, 0, 0, 0, 0, high, low] => {
            let ([a, b], [c, d]) = (high.to_be_bytes(), low.to_be_bytes());
            Some(Ipv4Addr::new(a, b, c, d))
        }
        _ => None,
    }
}

/// A host leads only to addresses that Headla does not call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Unsuitable;

impl std::fmt::Display for Unsuitable {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(
            "the host leads to an address that Headla does not call (link-local, unspecified, multicast or where cloud machines get their keys)",
        )
    }
}

impl std::error::Error for Unsuitable {}

/// Of the IPs that a host leads to, the ones that may be called. A host with unsuitable ones only is refused; one that leads nowhere
/// breaks no rule and keeps its empty list.
pub fn suitable(found: Vec<IpAddr>) -> Result<Vec<IpAddr>, Unsuitable> {
    let leads_somewhere = !found.is_empty();
    let kept: Vec<IpAddr> = found
        .into_iter()
        .filter(|ip| !is_unsuitable_ip(*ip))
        .collect();
    if kept.is_empty() && leads_somewhere {
        return Err(Unsuitable);
    }
    Ok(kept)
}

#[cfg(test)]
#[path = "outbound_tests.rs"]
mod tests;
