//! The real network behind [`ProviderHttp`]: `headla-net`'s client, with a time limit and a size limit. A provider is reached over
//! https; an address that is not (`http://`) is allowed only for this machine, so a test or a provider on a developer's computer
//! works and a provider on the internet never sends a code or a token in the clear (ASVS V12.2.1).

use super::http::{Answer, ProviderHttp, MAX_BODY, TIMEOUT};
use async_trait::async_trait;
use headla_core::net::hosts::OutboundHosts;
use headla_net::{Client, SendError};

/// The client every provider call goes through.
pub struct NetHttp {
    client: Client,
}

impl std::fmt::Debug for NetHttp {
    /// Names the type only.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("NetHttp").finish_non_exhaustive()
    }
}

/// The host of an address (`https://host:port/path`).
fn host_of(url: &str) -> &str {
    let rest = url.split_once("://").map_or("", |(_, r)| r);
    let authority = rest.split(['/', '?', '#']).next().unwrap_or("");
    let authority = authority.rsplit_once('@').map_or(authority, |(_, h)| h);
    match authority.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or(""),
        None => authority.split(':').next().unwrap_or(""),
    }
}

/// May the address be called: https, or http for this machine only.
fn allowed(url: &str) -> Result<(), String> {
    if url.starts_with("https://")
        || (url.starts_with("http://") && headla_core::transport::is_local_host(host_of(url)))
    {
        Ok(())
    } else {
        Err("a provider is reached over https".into())
    }
}

fn answer(r: headla_net::Response) -> Result<Answer, String> {
    let body = r
        .body
        .map_err(|e| format!("the answer could not be read: {e}"))?;
    Ok(Answer {
        status: r.status.as_u16(),
        body: String::from_utf8(body).map_err(|_| "the answer is not text".to_string())?,
    })
}

/// What the server log and the flow are told about a call that failed. The person who signs in is told nothing of it, so the log is
/// where the operator reads that a host is not listed.
fn failed(e: SendError) -> String {
    let why = match e {
        SendError::NoRoots => {
            "this system has no root certificates to check a provider with".into()
        }
        SendError::Request(why) => why,
        SendError::Unreachable(why) => format!("the provider could not be reached: {why}"),
    };
    tracing::warn!(error = %why, "a call to a sign-in provider failed");
    why
}

impl NetHttp {
    /// A client that calls `hosts` and no other.
    pub fn new(hosts: OutboundHosts) -> NetHttp {
        NetHttp {
            client: Client::new(hosts),
        }
    }
}

#[async_trait]
impl ProviderHttp for NetHttp {
    async fn get(&self, url: &str, headers: &[(&str, String)]) -> Result<Answer, String> {
        allowed(url)?;
        let call = self.client.get(url, headers, MAX_BODY);
        let r = tokio::time::timeout(TIMEOUT, call)
            .await
            .map_err(|_| "the provider did not answer in time".to_string())?;
        answer(r.map_err(failed)?)
    }

    async fn post_form(
        &self,
        url: &str,
        form: &[(&str, &str)],
        headers: &[(&str, String)],
    ) -> Result<Answer, String> {
        allowed(url)?;
        let mut all: Vec<(&str, String)> = headers.to_vec();
        all.push(("Content-Type", "application/x-www-form-urlencoded".into()));
        let body = super::pkce::query(form);
        let call = self.client.post(url, &all, body, MAX_BODY);
        let r = tokio::time::timeout(TIMEOUT, call)
            .await
            .map_err(|_| "the provider did not answer in time".to_string())?;
        answer(r.map_err(failed)?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::logs::{capture_lines, names};
    use headla_testkit::receiver::Receiver;
    use std::sync::Arc;

    #[test]
    fn a_provider_is_reached_over_https_or_on_this_machine() {
        assert!(allowed("https://accounts.google.com/o/oauth2/v2/auth").is_ok());
        assert!(allowed("http://127.0.0.1:8123/token").is_ok());
        assert!(allowed("http://localhost/token").is_ok());
        assert!(allowed("http://[::1]:9/x").is_ok());
        assert!(allowed("http://idp.example.com/token").is_err());
        assert!(allowed("http://127.0.0.1.evil.com/token").is_err());
        assert!(allowed("http://localhost@evil.com/token").is_err());
        assert!(allowed("ftp://127.0.0.1/x").is_err());
    }

    #[test]
    fn the_host_is_read_from_the_authority() {
        assert_eq!(host_of("https://a.example.com:8443/x?y=1"), "a.example.com");
        assert_eq!(host_of("http://user:pw@127.0.0.1:80/"), "127.0.0.1");
        assert_eq!(host_of("http://[::1]:9/x"), "::1");
    }

    /// The closest existing test, `a_provider_is_reached_over_https_or_on_this_machine`, reads the address only and makes no call.
    #[tokio::test]
    async fn a_provider_whose_name_leads_to_an_unsuitable_address_is_refused_and_gets_nothing() {
        let receiver = Receiver::start(&[], 200).await;
        // 0.0.0.0 reaches the receiver on this machine, so a call that is not refused is heard.
        let http = NetHttp {
            client: Client::with_lookup(
                OutboundHosts::Every,
                Arc::new(|_| {
                    Ok(["0.0.0.0", "169.254.169.254"]
                        .iter()
                        .filter_map(|ip| ip.parse().ok())
                        .collect())
                }),
            ),
        };
        let url = receiver.url.replace("127.0.0.1", "provider.localhost");
        let form = [("code", "a-code")];
        for refused in [
            http.get(&url, &[]).await,
            http.post_form(&url, &form, &[]).await,
        ] {
            let why = refused.expect_err("the call is refused");
            assert!(why.contains("does not call"), "{why}");
        }
        assert!(receiver.seen().is_empty());
    }

    /// The closest existing test, the one above, is about the IP a name leads to; here the host itself is not one the operator listed.
    #[tokio::test]
    async fn a_provider_that_the_operator_has_not_listed_is_not_called_and_the_log_names_its_host()
    {
        let receiver = Receiver::start(&[], 200).await;
        let http = |list: &str| NetHttp::new(OutboundHosts::parse(list).unwrap());
        let (logged, _guard) = capture_lines();
        for refused in [
            http("idp.example.com").get(&receiver.url, &[]).await,
            http("idp.example.com")
                .post_form(&receiver.url, &[], &[])
                .await,
        ] {
            let why = refused.expect_err("the call is refused");
            assert!(why.contains("operator"), "{why}");
        }
        assert!(receiver.seen().is_empty());
        let lines = names(&logged);
        assert_eq!(lines.len(), 2, "{lines:?}");
        assert!(lines[0].contains("127.0.0.1"), "{lines:?}");
        let answer = http("127.0.0.1").get(&receiver.url, &[]).await;
        assert_eq!(answer.map(|a| a.status), Ok(200));
    }
}
