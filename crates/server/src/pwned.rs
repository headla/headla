//! The client of the Pwned Passwords range service (`GET /range/{first five hex characters of the
//! SHA-1 digest}`), used by the optional breached-password check. It is the only call Headla
//! makes to a third party by itself, and only when a person who may change settings turned the
//! check on. Only five characters of a digest are sent, never the password; the request carries
//! `Add-Padding: true` so the size of the answer says nothing about the prefix.
//!
//! `HEADLA_PWNED_URL` points it at another address (a mirror of the service, or a test); the
//! default is `https://api.pwnedpasswords.com`. An answer that is not `200`, is too large or
//! comes too late is an error, which the check turns into "allowed" (it fails open).

use crate::Config;
use async_trait::async_trait;
use headla_core::net::hosts::OutboundHosts;
use headla_net::{Client, SendError};
use headla_services::auth::breach::RangeSource;

/// The service's address when nothing else is set.
pub const DEFAULT_URL: &str = "https://api.pwnedpasswords.com";
/// The largest answer read (a range is about 40 KB, a padded one up to 1,000 lines).
const MAX_BODY: usize = 1 << 20;

pub struct PwnedRange {
    base: String,
    client: Client,
}

impl std::fmt::Debug for PwnedRange {
    /// Names the type only: it holds services, connections or secrets that `{:?}` must not write.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PwnedRange").finish_non_exhaustive()
    }
}

impl PwnedRange {
    /// A client of the service at `base` (`https://…` or, for a test, `http://…`) that calls `hosts` and no other.
    pub fn new(base: &str, hosts: OutboundHosts) -> PwnedRange {
        PwnedRange {
            base: base.trim_end_matches('/').to_string(),
            client: Client::new(hosts),
        }
    }

    /// The client of the service that `cfg` names. An address the operator gave needs no place in the list of hosts (`listed`); the
    /// public service does.
    pub fn of(cfg: &Config, listed: &OutboundHosts) -> PwnedRange {
        let hosts = if cfg.pwned_url_given {
            OutboundHosts::only(&cfg.pwned_url)
        } else {
            listed.clone()
        };
        PwnedRange::new(&cfg.pwned_url, hosts)
    }
}

#[async_trait]
impl RangeSource for PwnedRange {
    async fn range(&self, prefix: &str) -> Result<String, String> {
        let url = format!("{}/range/{prefix}", self.base);
        let headers = [
            ("Add-Padding", "true".to_string()),
            ("User-Agent", "headla".to_string()),
        ];
        let response = self
            .client
            .get(&url, &headers, MAX_BODY)
            .await
            .map_err(|e| match e {
                SendError::NoRoots => {
                    "this system has no root certificates to check the range service with".into()
                }
                SendError::Request(why) => why,
                SendError::Unreachable(why) => {
                    format!("the range service could not be reached: {why}")
                }
            })?;
        if response.status != 200 {
            return Err(format!("the range service answered {}", response.status));
        }
        let body = response
            .body
            .map_err(|e| format!("the answer could not be read: {e}"))?;
        String::from_utf8(body).map_err(|_| "the answer is not text".into())
    }
}
