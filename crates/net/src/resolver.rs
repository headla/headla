//! From the host of a call to the IPs it may go to (OWASP ASVS 5.0.0 V1.3.6). The connector looks a name up through [`Resolver`] and
//! connects to one of the IPs it gets back, so what was checked is what is connected to: a name cannot change in between. An IP that is
//! written in the address is not looked up, so the client asks [`check_literal`] first. The rule is `headla_core::net::outbound`.

use headla_core::net::outbound::{is_unsuitable_ip, suitable, Unsuitable};
use hyper_util::client::legacy::connect::dns::Name;
use std::error::Error;
use std::net::{IpAddr, SocketAddr, ToSocketAddrs};
use std::sync::Arc;
use std::{io, vec};
use tower::util::BoxCloneSyncService;

/// The look-up of a host name: every IP it leads to. It may block; it runs on a thread for such work.
pub type Lookup = Arc<dyn Fn(&str) -> io::Result<Vec<IpAddr>> + Send + Sync>;

/// The look-up of the operating system.
pub(crate) fn system(host: &str) -> io::Result<Vec<IpAddr>> {
    Ok((host, 0).to_socket_addrs()?.map(|a| a.ip()).collect())
}

/// Is a refusal of the resolver the reason of `error`, however deep the client has wrapped it?
pub(crate) fn refused(error: &(dyn Error + 'static)) -> bool {
    std::iter::successors(Some(error), |e| (*e).source()).any(|e| e.is::<Unsuitable>())
}

/// Refuse the host of an address when it is itself an unsuitable IP (an IPv6 address has its brackets); a name passes.
pub(crate) fn check_literal(host: &str) -> Result<(), Unsuitable> {
    let host = host.trim_start_matches('[').trim_end_matches(']');
    match host.parse::<IpAddr>() {
        Ok(ip) if is_unsuitable_ip(ip) => Err(Unsuitable),
        _ => Ok(()),
    }
}

pub(crate) type Failure = Box<dyn Error + Send + Sync>;

/// What the connector asks for the addresses of a name: a service that answers with [`resolve`].
pub(crate) type Resolver = BoxCloneSyncService<Name, vec::IntoIter<SocketAddr>, Failure>;

/// Look `name` up and pass on only the IPs that may be called.
pub(crate) async fn resolve(
    lookup: Lookup,
    name: Name,
) -> Result<vec::IntoIter<SocketAddr>, Failure> {
    let found = tokio::task::spawn_blocking(move || lookup(name.as_str())).await??;
    // Port 0 stands for the port of the address that is called.
    let addresses: Vec<SocketAddr> = suitable(found)?
        .into_iter()
        .map(|ip| SocketAddr::new(ip, 0))
        .collect();
    Ok(addresses.into_iter())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::str::FromStr;

    async fn resolved(ips: &'static [&'static str]) -> Result<Vec<String>, Failure> {
        let lookup: Lookup = Arc::new(|_| Ok(ips.iter().filter_map(|i| i.parse().ok()).collect()));
        let name = Name::from_str("hooks.example.com")?;
        let found = resolve(lookup, name).await?;
        Ok(found.map(|a| a.to_string()).collect())
    }

    #[tokio::test]
    async fn a_name_with_good_and_unsuitable_addresses_leads_to_the_good_ones_only() {
        let mixed = &["169.254.169.254", "10.0.0.5", "fe80::1", "::1", "0.0.0.0"];
        assert_eq!(
            resolved(mixed).await.expect("some are good"),
            ["10.0.0.5:0", "[::1]:0"]
        );
    }

    #[tokio::test]
    async fn a_name_without_a_good_address_is_refused_and_one_without_any_address_is_not_blamed() {
        let refused = resolved(&["169.254.169.254", "ff02::1"]).await;
        assert!(refused.is_err_and(|e| super::refused(e.as_ref())));
        assert_eq!(resolved(&[]).await.expect("no rule is broken").len(), 0);
    }
}
