//! What a provider's answer leads to, in the sign-in engine (issue #127): signing in (or up), linking a provider to the account of a
//! signed-in person, proving who they are again with a provider, and the ticket of a sign-in that waits for its second factor
//! (the code that finishes it is in `pending.rs`). The rules about
//! which account a provider's person is are in `headla_core::auth::identity`; here they are applied, with the record of each step
//! (a security event) and a notice by email.

use super::flow::{refused, Begun, Intent, Params};
use super::identity::ProviderIdentity;
use super::oidc::Verified;
use super::{Fail, Preset, ProviderConfig};
use crate::auth::engine::Extras;
use crate::auth::methods::{AuthMethod, Proof, Subject};
use crate::auth::session::Tokens;
use crate::auth::{AuthService, Origin};
use crate::users::account_of;
use headla_core::auth::identity::mfa_counts;
use headla_core::items::told;
use headla_core::*;
use headla_db::Purpose;

/// What the callback of a provider led to.
#[derive(Debug)]
pub enum Finished {
    /// Signed in: the tokens.
    Tokens(Tokens),
    /// Signed in but for the code of the second factor: the ticket to come back with.
    Pending(String),
    /// Proved again: the ticket that lets the person link, unlink or add a password for a few minutes.
    Fresh(String),
    /// A provider was linked to the account.
    Linked(String),
}

/// The key an identity is kept under: the provider's issuer and the subject there, so a provider that moves to another issuer never
/// matches the people of the old one.
pub(super) fn subject_key(v: &Verified) -> String {
    format!("{}|{}", v.issuer, v.subject)
}

pub(super) fn actor(id: Option<&str>, from: &Origin) -> Caller {
    Caller {
        user: id.map(str::to_string),
        ip: from.ip.clone(),
        agent: from.user_agent.clone(),
        request: from.request.clone(),
        ..Caller::anon()
    }
}

impl AuthService {
    /// The method, its preset and its settings, for a provider that is turned on.
    pub(crate) async fn provider(
        &self,
        id: &str,
    ) -> ApiResult<(&'static dyn AuthMethod, Preset, ProviderConfig)> {
        let found = self.method(id).and_then(|m| m.preset().map(|p| (m, p)));
        let missing = || {
            ApiError::RouteNotFound(format!(
                "There is no sign-in provider \"{id}\".",
                id = told(id)
            ))
        };
        let (method, preset) = found.ok_or_else(missing)?;
        match self.providers.config(id).await? {
            Some(cfg) if cfg.enabled => Ok((method, preset, cfg)),
            _ => Err(ApiError::RouteNotFound(format!(
                "The sign-in with {} is not turned on.",
                method.meta().label
            ))),
        }
    }

    /// Start a redirect for the caller's intent and give the address to send the person to. Linking and proving again are for a
    /// signed-in person (the caller checks the proof for linking before this).
    pub async fn begin_provider(
        &self,
        id: &str,
        intent: Intent,
        who: Option<&Caller>,
        remember: bool,
    ) -> ApiResult<Begun> {
        let (_, preset, cfg) = self.provider(id).await?;
        let user = who.and_then(|c| c.user.as_deref());
        if intent != Intent::SignIn && user.is_none() {
            return Err(ApiError::forbidden());
        }
        if intent == Intent::Fresh {
            let linked = self
                .providers
                .identities
                .of_user(user.unwrap_or_default())
                .await?;
            if !linked.iter().any(|i| i.provider == id) {
                return Err(ApiError::ForbiddenBecause(
                    "Your account has no sign-in with this provider.".into(),
                ));
            }
        }
        self.providers
            .begin((&cfg, &preset), (intent, user, remember))
            .await
    }

    /// Finish what the provider sent back to the callback.
    pub async fn finish_provider(
        &self,
        id: &str,
        (params, binding): (&Params, &str),
        from: Origin,
    ) -> ApiResult<Finished> {
        let (method, preset, cfg) = self.provider(id).await?;
        let (flow, verified) = self
            .providers
            .finish((&cfg, &preset), (params, binding))
            .await?;
        let key = subject_key(&verified);
        match Intent::parse(&flow.intent) {
            Some(Intent::SignIn) => {
                self.provider_sign_in(method, &cfg, (verified, key), flow.remember, from)
                    .await
            }
            Some(Intent::Link) => {
                self.provider_link(id, flow.user_id.as_deref(), (&verified, &key), from)
                    .await
            }
            Some(Intent::Fresh) => self.provider_fresh(id, flow.user_id.as_deref(), &key).await,
            None => Err(refused(id, Fail("the flow has no known intent"))),
        }
    }

    pub(super) async fn provider_sign_in(
        &self,
        method: &'static dyn AuthMethod,
        cfg: &ProviderConfig,
        (verified, key): (Verified, String),
        remember: bool,
        from: Origin,
    ) -> ApiResult<Finished> {
        let id = method.id();
        let (user, link) = self.account_for(cfg, (&verified, &key), &from).await?;
        if user.status != "active" {
            self.rejected("account_not_active", &user.email, Some(&user), &from)
                .await;
            return Err(ApiError::ForbiddenBecause(
                "This account cannot sign in.".into(),
            ));
        }
        // Neither the link nor the use is written here, and a role that may not be used from this address is not named: the end of
        // the sign-in does both, after the code of the second factor (issue #1326).
        let identity = ProviderIdentity {
            provider: id.into(),
            key,
            email: verified.email.clone().unwrap_or_default(),
            link,
        };
        let waits = identity.payload(remember);
        let proof = Proof {
            method: id,
            subject: Subject::External {
                issuer: verified.issuer.clone(),
                subject: verified.subject.clone(),
            },
            email: verified.email.clone(),
            email_verified: verified.email_verified,
            name: verified.name.clone(),
            amr: vec![id],
            account: Some(user.clone()),
            second_factor_done: mfa_counts(cfg.trust_mfa, &verified.amr),
            identity: Some(identity),
        };
        let extras = Extras {
            otp: None,
            remember,
            kept: None,
        };
        match self
            .finish_sign_in(method, proof, &user.email, extras, from.clone())
            .await
        {
            Ok(tokens) => Ok(Finished::Tokens(tokens)),
            Err(ApiError::OtpRequired) => Ok(Finished::Pending(
                self.one_time
                    .ticket(&user.id, Purpose::Pending, &waits)
                    .await?,
            )),
            Err(e) => Err(e),
        }
    }

    /// Link the provider to the account of the signed-in person who asked (they proved who they are before the flow began).
    pub(super) async fn provider_link(
        &self,
        id: &str,
        user: Option<&str>,
        (v, key): (&Verified, &str),
        from: Origin,
    ) -> ApiResult<Finished> {
        let user = account_of(&*self.users, user.ok_or_else(ApiError::forbidden)?)
            .await?
            .ok_or_else(ApiError::forbidden)?;
        let identity = (id, key, v.email.as_deref().unwrap_or(""));
        self.link_identity(&user, identity, "profile", &from)
            .await?;
        Ok(Finished::Linked(id.to_string()))
    }

    /// The person signed in again with a provider their account has: give the ticket for a link, an unlink or a new password.
    async fn provider_fresh(&self, id: &str, user: Option<&str>, key: &str) -> ApiResult<Finished> {
        let user = user.ok_or_else(ApiError::forbidden)?;
        if self.providers.identities.owner(id, key).await?.as_deref() != Some(user) {
            return Err(ApiError::ForbiddenBecause(
                "That is not the account of the provider that is linked to yours.".into(),
            ));
        }
        Ok(Finished::Fresh(
            self.one_time.ticket(user, Purpose::Fresh, id).await?,
        ))
    }
}
