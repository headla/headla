//! What the providers need to run: the settings an administrator gave each one (the client secret sealed, opened only here), the
//! network client, and the stores of the sign-ins in flight and of the linked identities.

use super::{Preset, ProviderConfig, ProviderHttp};
use headla_core::net::address::web_address_fault;
use headla_core::net::hosts::OutboundHosts;
use headla_core::net::transport::{host_of, is_local_host};
use headla_core::*;
use headla_db::{FlowRepository, IdentityRepository, ProviderRepository, ProviderRow};
use headla_secrets::SecretBox;
use std::sync::Arc;

/// The purpose the client secrets are sealed under (a key of its own, derived from the server secret).
pub const SECRET_PURPOSE: &str = "provider-secret";

/// The longest client id, in characters.
pub const MAX_CLIENT_ID_LEN: usize = 300;
/// The longest address of a provider, in characters.
const MAX_ISSUER_LEN: usize = 300;
/// The longest client secret, in characters.
pub const MAX_CLIENT_SECRET_LEN: usize = 1024;

/// Refuse a text of more than `most` characters.
fn short(field: &str, text: &str, most: usize) -> ApiResult<()> {
    if text.chars().count() > most {
        return Err(ApiError::field(
            field,
            format!("At most {most} characters."),
        ));
    }
    Ok(())
}

/// A client id as it is saved: trimmed, not too long, without control characters.
pub(super) fn check_client_id(id: &str) -> ApiResult<String> {
    let id = id.trim();
    short("client_id", id, MAX_CLIENT_ID_LEN)?;
    if id.chars().any(char::is_control) {
        return Err(ApiError::field("client_id", "That is not a client id."));
    }
    Ok(id.to_string())
}

/// Refuse a client secret that is too long.
pub(super) fn check_client_secret(secret: &str) -> ApiResult<()> {
    short("client_secret", secret, MAX_CLIENT_SECRET_LEN)
}

/// Refuse an address of a provider that is not https (or http for this machine alone), or that has a name, a password, a query or a
/// fragment in it (an issuer has none: OpenID Connect Discovery 1.0 section 3).
pub(super) fn check_issuer(issuer: &str) -> ApiResult<()> {
    let bad = |why: &str| ApiError::field("issuer", why);
    short("issuer", issuer, MAX_ISSUER_LEN)?;
    let local = issuer.starts_with("http://") && is_local_host(&host_of(issuer));
    if !issuer.starts_with("https://") && !local {
        return Err(bad("Give a web address that starts with https://."));
    }
    web_address_fault(issuer).map_or(Ok(()), |fault| Err(bad(&format!("The address {fault}."))))
}

/// Refuse a provider with a host that the operator does not let Headla call: when the provider is on, or when `row` has another
/// address of its own than `before`. One whose host was taken from the list can still be turned off. At its preset address a provider
/// needs its further hosts too. Another OpenID provider names its further addresses while somebody signs in; those are refused when
/// they are called.
pub(super) fn check_hosts(
    hosts: &OutboundHosts,
    preset: &Preset,
    (before, row): (Option<&ProviderRow>, &ProviderRow),
) -> ApiResult<()> {
    let own = row.issuer.as_str();
    let new = !own.is_empty() && before.is_none_or(|b| b.issuer != own);
    if !row.enabled && !new {
        return Ok(());
    }
    let base = if own.is_empty() { preset.issuer } else { own };
    let further = if base == preset.issuer {
        preset.further_hosts
    } else {
        &[]
    };
    hosts
        .check_url(base)
        .and_then(|()| further.iter().try_for_each(|host| hosts.check(host)))
        .map_err(|no| ApiError::field("issuer", no.to_string()))
}

pub(crate) struct Providers {
    pub(super) rows: Arc<dyn ProviderRepository>,
    pub(crate) identities: Arc<dyn IdentityRepository>,
    pub(super) flows: Arc<dyn FlowRepository>,
    pub(super) sealed: SecretBox,
    pub(crate) http: Arc<dyn ProviderHttp>,
    /// The public address of this project: the redirect addresses are made from it.
    pub(super) public_url: String,
}

crate::opaque_debug!(Providers);

impl Providers {
    pub(crate) fn new(
        stores: (
            Arc<dyn ProviderRepository>,
            Arc<dyn IdentityRepository>,
            Arc<dyn FlowRepository>,
        ),
        sealed: SecretBox,
        http: Arc<dyn ProviderHttp>,
        public_url: &str,
    ) -> Providers {
        Providers {
            rows: stores.0,
            identities: stores.1,
            flows: stores.2,
            sealed,
            http,
            public_url: public_url.trim_end_matches('/').to_string(),
        }
    }

    /// The address a provider sends the person back to.
    pub(super) fn redirect_uri(&self, id: &str) -> String {
        format!("{}/auth/{id}/callback", self.public_url)
    }

    /// The settings of a provider, with its secret opened; a secret that cannot be opened (a key that is gone) is none.
    pub(crate) fn config_of(&self, row: &ProviderRow) -> ProviderConfig {
        let secret = row.client_secret_enc.as_deref().and_then(|s| {
            self.sealed
                .open(s)
                .map_err(|e| tracing::error!(provider = %row.id, error = %e, "a client secret could not be opened"))
                .ok()
        });
        ProviderConfig {
            id: row.id.clone(),
            enabled: row.enabled,
            client_id: row.client_id.clone(),
            client_secret: secret,
            issuer: row.issuer.clone(),
            signup_enabled: row.signup_enabled,
            signup_role: row.signup_role.clone(),
            allowed_domains: row.allowed_domains.clone(),
            trust_mfa: row.trust_mfa,
            redirect_uri: self.redirect_uri(&row.id),
        }
    }

    /// The settings of a provider, if the administrator saved any.
    pub(crate) async fn config(&self, id: &str) -> ApiResult<Option<ProviderConfig>> {
        Ok(self.rows.get(id).await?.map(|r| self.config_of(&r)))
    }

    /// The ids of the providers that are turned on.
    pub(crate) async fn enabled(&self) -> ApiResult<Vec<String>> {
        Ok(self
            .rows
            .all()
            .await?
            .into_iter()
            .filter(|r| r.enabled)
            .map(|r| r.id)
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_issuer_is_https_or_this_machine() {
        let long = format!("{:a<301}", "https://idp.example.com/");
        for good in [
            "https://idp.example.com",
            "https://login.example.com/tenant/v2.0",
            "http://127.0.0.1:9000",
            "http://localhost:9000/realm",
            "http://[::1]:9000",
            &long[..300],
        ] {
            assert_eq!(check_issuer(good), Ok(()), "{good}");
        }
        let https = "Give a web address that starts with https://.";
        let person = "The address has a user name or a password in it.";
        let query = "The address has a query or a fragment.";
        for (bad, why) in [
            ("http://idp.example.com", https),
            ("javascript:alert(1)", https),
            ("https://a b.example.com", "The address has no host name"),
            ("https://", "The address has no host name"),
            // What stands before the `@` is a name and a password, not this machine.
            ("http://localhost:x@evil.test", https),
            ("http://localhost@evil.test", https),
            ("http://evil.test#@localhost", https),
            ("https://user:pw@idp.example.com", person),
            ("http://user@localhost", person),
            ("https://idp.example.com?a=b", query),
            (&long, "At most 300 characters."),
        ] {
            let fields = check_issuer(bad).expect_err(bad).field_errors();
            assert_eq!(fields[0].field, "issuer");
            assert!(fields[0].message.starts_with(why), "{bad}: {fields:?}");
        }
    }
}
