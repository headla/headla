//! The identity a provider's sign-in was made with, from the callback to the end of the sign-in (issue #1326). The link of a verified
//! address and the record of the last use are written only by [`AuthService::use_identity`], which the engine calls once the person
//! gave the code of their second factor (when they have one) and is allowed at their address. Until then nothing is written, and a
//! sign-in that waits for its code carries the identity in its ticket.

use crate::auth::{AuthService, Origin};
use headla_core::*;

/// The identity of a provider sign-in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ProviderIdentity {
    /// The id of the provider (`google`).
    pub provider: String,
    /// The key the identity is kept under (`subject_key`).
    pub key: String,
    /// The address the provider gave, or none (empty).
    pub email: String,
    /// The identity is not linked yet: the verified address found the account, and the end of the sign-in makes the link.
    pub link: bool,
}

impl ProviderIdentity {
    /// The payload of the ticket of a sign-in that waits for its code: `{provider}|{remember}|{the identity}`.
    pub(super) fn payload(&self, remember: bool) -> String {
        let identity = serde_json::json!([self.link, self.key, self.email]);
        format!("{}|{}|{identity}", self.provider, u8::from(remember))
    }

    /// The identity in a ticket's [`payload`](Self::payload); none in a ticket made before tickets carried it.
    pub(super) fn of_payload(payload: &str) -> Option<ProviderIdentity> {
        let mut parts = payload.splitn(3, '|');
        let (provider, _, identity) = (parts.next()?, parts.next()?, parts.next()?);
        let (link, key, email) = serde_json::from_str(identity).ok()?;
        Some(ProviderIdentity {
            provider: provider.into(),
            key,
            email,
            link,
        })
    }
}

impl AuthService {
    /// Does `identity` still lead to `user`? What was decided at the callback can change while the sign-in waits for its code: a link to
    /// be made stands on the verified address of an account that is no administrator's (issue #1850), any other sign-in on the link the account has (issue #1452).
    pub(super) async fn still_leads_to(
        &self,
        identity: &ProviderIdentity,
        user: &User,
    ) -> ApiResult<bool> {
        if identity.link {
            let same = identity.email.trim().to_lowercase() == user.email.to_lowercase();
            return Ok(user.email_verified && same && !self.is_administrator(&user.id).await?);
        }
        let identities = &self.providers.identities;
        let owner = identities.owner(&identity.provider, &identity.key).await?;
        Ok(owner.as_ref() == Some(&user.id))
    }

    /// `user` signs in with `identity`, and nothing is left to refuse it: make the link that waited for this, and record the use.
    pub(in crate::auth) async fn use_identity(
        &self,
        user: &User,
        identity: &ProviderIdentity,
        from: &Origin,
    ) -> ApiResult<()> {
        let ProviderIdentity {
            provider,
            key,
            email,
            link,
        } = identity;
        if *link {
            self.link_identity(user, (provider, key, email), "email", from)
                .await?;
        }
        let _ = self.providers.identities.used(provider, key).await;
        Ok(())
    }

    /// Link a provider's person to `user` as [`add_identity`](Self::add_identity) does, unless they are linked already. Refused when
    /// they are linked to another account.
    pub(super) async fn link_identity(
        &self,
        user: &User,
        (provider, key, email): (&str, &str, &str),
        how: &str,
        from: &Origin,
    ) -> ApiResult<()> {
        match self.providers.identities.owner(provider, key).await? {
            Some(owner) if owner == user.id => Ok(()),
            Some(_) => Err(ApiError::conflict(
                "That account of the provider is linked to another account here.",
            )),
            None => {
                self.add_identity(user, (provider, key, email), how, from)
                    .await
            }
        }
    }
}
