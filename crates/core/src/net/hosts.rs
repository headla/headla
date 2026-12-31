//! The hosts that Headla may call (`HEADLA_OUTBOUND_HOSTS`; OWASP ASVS 5.0.0 V13.2.4 and V13.2.5: an allowlist of the systems the server
//! may talk to and load from). The outbound client (`headla-net`) and the mailer (`headla-mail`) ask here before they connect, and the
//! forms of a webhook, a sign-in provider and the mail server ask when an address is saved, so all of them judge a host alike.
//!
//! Pure code: it reads text and looks no name up.

use super::origins::host_and_port;
use super::transport::{host_of, without_brackets};
use crate::items::told;
use std::net::IpAddr;

/// The hosts that may be called.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum OutboundHosts {
    /// Every host (the default).
    #[default]
    Every,
    /// Only these, in the form of [`plain`]; one that begins with a dot stands for every name below it.
    Listed(Vec<String>),
}

/// A host that the operator has not listed, in the form a person reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotListed(String);

impl std::fmt::Display for NotListed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "Headla may not call \"{host}\": the operator of this server has to allow the host (HEADLA_OUTBOUND_HOSTS).",
            host = told(&self.0)
        )
    }
}

impl std::error::Error for NotListed {}

impl OutboundHosts {
    /// Nothing is every host; anything else is a list of host names and `*.example.com`, separated by commas. An entry that is neither is
    /// an error that names it.
    pub fn parse(text: &str) -> Result<OutboundHosts, String> {
        if text.trim().is_empty() {
            return Ok(OutboundHosts::Every);
        }
        text.split(',')
            .map(|entry| {
                let entry = entry.trim();
                listed(entry).ok_or_else(|| {
                    format!(
                        "\"{entry}\" is not a host name. Write each host as in hooks.example.com, or *.example.com for every name below it, separated by commas, without https://, a port or a path",
                        entry = told(entry)
                    )
                })
            })
            .collect::<Result<Vec<_>, _>>()
            .map(OutboundHosts::Listed)
    }

    /// Only the host of `url`: what the operator named in a variable of its own needs no place in the list, and a client that is made
    /// for it calls nothing else.
    pub fn only(url: &str) -> OutboundHosts {
        OutboundHosts::Listed(vec![plain(&host_of(url))])
    }

    /// Refuse `host` (an IPv6 address with or without its brackets) when it may not be called.
    pub fn check(&self, host: &str) -> Result<(), NotListed> {
        let OutboundHosts::Listed(entries) = self else {
            return Ok(());
        };
        let host = plain(host);
        let covers = |entry: &String| match entry.strip_prefix('.') {
            Some(_) => host.ends_with(entry.as_str()) && host != *entry,
            None => host == *entry,
        };
        if entries.iter().any(covers) {
            Ok(())
        } else {
            Err(NotListed(host))
        }
    }

    /// [`check`](Self::check) for the host of a web address.
    pub fn check_url(&self, url: &str) -> Result<(), NotListed> {
        self.check(&host_of(url))
    }
}

/// A host in the one form that is compared: small letters, no brackets, no dot at the end, an IP as Rust writes it.
fn plain(host: &str) -> String {
    let host = without_brackets(host.trim());
    match host.parse::<IpAddr>() {
        Ok(ip) => ip.to_canonical().to_string(),
        Err(_) => host.strip_suffix('.').unwrap_or(host).to_ascii_lowercase(),
    }
}

/// One entry of the list as it is kept, or None when it is not a host.
fn listed(entry: &str) -> Option<String> {
    let (below, name) = match entry.strip_prefix("*.") {
        Some(name) => (true, plain(name)),
        None => (false, plain(entry)),
    };
    if name.parse::<IpAddr>().is_ok() {
        return (!below).then_some(name);
    }
    let whole = name.split('.').all(|label| !label.is_empty());
    match host_and_port(&name) {
        Ok((_, None)) if whole => Some(if below { format!(".{name}") } else { name }),
        _ => None,
    }
}

#[cfg(test)]
#[path = "hosts_tests.rs"]
mod tests;
