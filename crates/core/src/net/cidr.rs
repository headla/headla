//! A network of addresses in CIDR form (`203.0.113.0/24`, `2001:db8::/32`), or one address. The trusted proxies and the
//! address lists of the roles (issue #1173) read their entries with it, so both understand an entry the same way.
//!
//! An IPv4 address written as IPv6 (`::ffff:10.0.0.1`) is the IPv4 address, in an entry and in the address asked about.

use crate::items::told;
use std::fmt;
use std::net::IpAddr;

/// The addresses that share the first bits of one address. Two entries that mean the same addresses are written the same way
/// (`203.0.113.0/24`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Network {
    address: IpAddr,
    /// How many of the first bits count: 0 to 32 for IPv4, 0 to 128 for IPv6.
    prefix: u8,
}

impl Network {
    /// `address` or `address/prefix`; an address alone is the network of that one address. The error names the text.
    pub fn parse(text: &str) -> Result<Network, String> {
        let (address, prefix) = match text.split_once('/') {
            Some((a, p)) => (a, Some(p)),
            None => (text, None),
        };
        let address: IpAddr = address.trim().parse().map_err(|_| {
            format!(
                "\"{text}\" is not an IP address or range",
                text = told(text)
            )
        })?;
        let address = address.to_canonical();
        let max = if address.is_ipv4() { 32 } else { 128 };
        let prefix = match prefix {
            None => max,
            Some(p) => p
                .trim()
                .parse::<u8>()
                .ok()
                .filter(|n| *n <= max)
                .ok_or_else(|| {
                    format!(
                        "\"{text}\" has a prefix length that is not 0 to {max}",
                        text = told(text)
                    )
                })?,
        };
        Ok(Network { address, prefix })
    }

    /// Is `ip` in this network? An IPv4 network holds no IPv6 address, and the other way round.
    pub fn contains(&self, ip: IpAddr) -> bool {
        let ip = ip.to_canonical();
        ip.is_ipv4() == self.address.is_ipv4()
            && first(ip, self.prefix) == first(self.address, self.prefix)
    }

    /// Does `wider` hold every address of this network? Every network lies inside itself.
    pub fn is_inside(&self, wider: &Network) -> bool {
        wider.prefix <= self.prefix && wider.contains(self.address)
    }
}

/// The normal form: the first address and the prefix length, also for one address (`203.0.113.7/32`).
impl fmt::Display for Network {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}", first(self.address, self.prefix), self.prefix)
    }
}

/// `address` with every bit after the first `prefix` ones set to 0. `prefix` is at most the length of the address.
fn first(address: IpAddr, prefix: u8) -> IpAddr {
    let prefix = u32::from(prefix);
    match address {
        IpAddr::V4(a) => {
            let mask = u32::MAX.checked_shl(32 - prefix).unwrap_or(0);
            IpAddr::V4((u32::from(a) & mask).into())
        }
        IpAddr::V6(a) => {
            let mask = u128::MAX.checked_shl(128 - prefix).unwrap_or(0);
            IpAddr::V6((u128::from(a) & mask).into())
        }
    }
}

#[cfg(test)]
#[path = "cidr_tests.rs"]
mod tests;
