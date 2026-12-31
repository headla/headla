//! The edge settings from the environment: the reverse proxies to trust for the client address
//! (`HEADLA_TRUSTED_PROXIES`) and the header they write (`HEADLA_PROXY_HEADER`), the websites that may read the API from a browser
//! (`HEADLA_ALLOWED_ORIGINS`), the hosts that Headla may call (`HEADLA_OUTBOUND_HOSTS`), the general rate limits (`HEADLA_RATE_LIMIT`,
//! `HEADLA_RATE_LIMIT_WRITES`), the most items one answer holds (`HEADLA_MAX_LIMIT`) and the web addresses
//! (`HEADLA_PUBLIC_URL`, `HEADLA_PWNED_URL`). A value that cannot be read stops the start with a
//! message, so a typo never silently turns a protection off.

use crate::{Config, StartError};
use headla_core::net::address::web_address_fault;
use headla_core::net::hosts::OutboundHosts;
use headla_core::transport::{pwned_check, Allowed};
use headla_core::{AllowedOrigins, ApiLimits, MaxLimit, ProxyHeader, TrustedProxies};

/// `HEADLA_TRUSTED_PROXIES`: addresses and CIDR ranges separated by commas or spaces; empty means
/// no proxy is trusted. `header` is `HEADLA_PROXY_HEADER`, the one header of theirs that is read; empty means `x-forwarded-for`.
pub fn proxies_from(value: &str, header: &str) -> Result<TrustedProxies, String> {
    let proxies =
        TrustedProxies::parse(value).map_err(|why| format!("HEADLA_TRUSTED_PROXIES: {why}"))?;
    let header = ProxyHeader::parse(header).map_err(|why| format!("HEADLA_PROXY_HEADER: {why}"))?;
    Ok(proxies.reading(header))
}

/// `HEADLA_ALLOWED_ORIGINS`: origins separated by commas, or `none`; empty means every website.
pub fn origins_from(value: &str) -> Result<AllowedOrigins, String> {
    AllowedOrigins::parse(value).map_err(|why| format!("HEADLA_ALLOWED_ORIGINS: {why}"))
}

/// `HEADLA_OUTBOUND_HOSTS`: host names and `*.example.com` separated by commas; empty means every host.
pub fn hosts_from(value: &str) -> Result<OutboundHosts, String> {
    OutboundHosts::parse(value).map_err(|why| format!("HEADLA_OUTBOUND_HOSTS: {why}"))
}

/// Refuse a setting `name` that is not a web address, by its name and never with the value, which may hold a password (issue #1317).
fn address_check(name: &str, value: &str) -> Result<(), StartError> {
    match web_address_fault(value) {
        Some(why) => Err(StartError::Edge(format!(
            "{name} {why}. Write it as in https://www.example.com"
        ))),
        None => Ok(()),
    }
}

/// Check `HEADLA_PUBLIC_URL`, when it was given, and `HEADLA_PWNED_URL`. Gives the warning to print when passwords are checked over a
/// connection that is not encrypted and `allowed` names it.
pub fn addresses_check(cfg: &Config, allowed: &Allowed) -> Result<Option<String>, StartError> {
    if cfg.public_url_given {
        address_check("HEADLA_PUBLIC_URL", &cfg.public_url)?;
    }
    address_check("HEADLA_PWNED_URL", &cfg.pwned_url)?;
    pwned_check(&cfg.pwned_url, allowed).map_err(StartError::Plaintext)
}

/// One limit: empty keeps `default`, a whole number sets it (0 turns that limit off).
fn limit_from(name: &str, value: &str, default: u32) -> Result<u32, String> {
    let v = value.trim();
    if v.is_empty() {
        return Ok(default);
    }
    v.parse::<u32>()
        .map_err(|_| format!("{name} must be a whole number of requests a minute, not \"{v}\""))
}

/// `HEADLA_RATE_LIMIT` (reads a minute per caller) and `HEADLA_RATE_LIMIT_WRITES`, with `HEADLA_MAX_LIMIT` of the environment.
pub fn limits_from(reads: &str, writes: &str) -> Result<ApiLimits, String> {
    let default = ApiLimits::default();
    Ok(ApiLimits {
        reads_per_minute: limit_from("HEADLA_RATE_LIMIT", reads, default.reads_per_minute)?,
        writes_per_minute: limit_from(
            "HEADLA_RATE_LIMIT_WRITES",
            writes,
            default.writes_per_minute,
        )?,
        max_limit: MaxLimit::from_text(crate::config::max_limit().as_deref())?,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_limits_default_and_are_read_from_the_environment() {
        assert_eq!(limits_from("", " ").ok(), Some(ApiLimits::default()));
        let l = limits_from("1000", "50").ok();
        assert_eq!(
            l,
            Some(ApiLimits {
                reads_per_minute: 1000,
                writes_per_minute: 50,
                ..ApiLimits::default()
            })
        );
        assert_eq!(
            limits_from("0", "").ok().map(|l| l.reads_per_minute),
            Some(0)
        );
    }

    #[test]
    fn a_limit_that_is_not_a_number_stops_the_start_and_names_the_variable() {
        let why = limits_from("many", "").unwrap_err();
        assert!(
            why.contains("HEADLA_RATE_LIMIT") && why.contains("many"),
            "{why}"
        );
        let why = limits_from("", "-1").unwrap_err();
        assert!(why.contains("HEADLA_RATE_LIMIT_WRITES"), "{why}");
    }

    #[test]
    fn a_bad_proxy_list_names_the_variable_and_the_entry() {
        let why = proxies_from("10.0.0.0/8, nonsense", "").unwrap_err();
        assert!(
            why.contains("HEADLA_TRUSTED_PROXIES") && why.contains("nonsense"),
            "{why}"
        );
        assert_eq!(proxies_from("", ""), Ok(TrustedProxies::none()));
        // Issue #1858: so does a header that is neither of the two, also when no proxy is listed.
        let why = proxies_from("", "x-real-ip").unwrap_err();
        assert!(
            why.contains("HEADLA_PROXY_HEADER") && why.contains("x-real-ip"),
            "{why}"
        );
        let named = proxies_from("", "forwarded");
        let forwarded = TrustedProxies::none().reading(ProxyHeader::Forwarded);
        assert_eq!(named, Ok(forwarded));
    }
}
