//! The sign-in engine: every rule about what a proof of identity allows, written once for every method. A method
//! (`auth/methods`) only proves who someone is; here are the rate limit, the one answer to every failure, the
//! second factor after any method (`auth/factors`) unless the method covers it, the record of how the person signed
//! in (ASVS V16.3.1), the notice about a new device, and the session.

use super::login::Kept;
use super::methods::{AuthMethod, Env, Flow, Proof, Refusal, Step};
use super::providers::ProviderIdentity;
use super::session::{Seed, Tokens};
use super::{AuthService, Origin};
use crate::shared::crud::CrudService;
use headla_core::items::told;
use headla_core::*;
use serde_json::{json, Value};

/// A sign-in method as a list of them shows it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MethodInfo {
    pub id: &'static str,
    pub label: &'static str,
    pub description: &'static str,
    pub icon: &'static str,
    /// The word of the flow: `credentials`, `redirect`, `challenge` or `email_link`.
    pub flow: &'static str,
}

/// What the person gave besides the method's own input.
#[derive(Clone, Copy)]
pub(super) struct Extras<'a> {
    /// The authenticator or recovery code.
    pub otp: Option<&'a str>,
    /// "Keep me signed in".
    pub remember: bool,
    /// Set by [`AuthService::sign_in_by`], which took the sign-in's attempts before the proof: a rejection keeps them.
    pub kept: Option<&'a Kept>,
}

impl AuthService {
    /// The sign-in methods, in order.
    pub async fn methods(&self) -> Vec<MethodInfo> {
        // A provider is offered only when an administrator turned it on.
        let on = self.providers.enabled().await.unwrap_or_default();
        super::methods::shared()
            .all()
            .iter()
            .filter(|m| m.preset().is_none() || on.iter().any(|id| id == m.id()))
            .map(|m| {
                let meta = m.meta();
                MethodInfo {
                    id: m.id(),
                    label: meta.label,
                    description: meta.description,
                    icon: meta.icon,
                    flow: m.flow().word(),
                }
            })
            .collect()
    }

    /// The method with this id.
    pub fn method(&self, id: &str) -> Option<&'static dyn AuthMethod> {
        super::methods::shared().get(id)
    }

    /// The method that has this id; a 404 when there is none.
    fn known_method(&self, id: &str) -> ApiResult<&'static dyn AuthMethod> {
        self.method(id).ok_or_else(|| {
            ApiError::RouteNotFound(format!(
                "There is no sign-in method \"{id}\".",
                id = told(id)
            ))
        })
    }

    /// Is this id a provider that sends the person away (Google, GitHub, any OpenID provider)?
    pub fn is_provider(&self, id: &str) -> bool {
        self.method(id).is_some_and(|m| m.preset().is_some())
    }

    /// How long the person has to come back from a provider, in seconds (the life of the cookie that ties the flow to the browser).
    pub const FLOW_SECONDS: u64 = super::providers::FLOW_SECONDS;

    /// Sign in with the method that has this id, from the JSON the person sent (`/auth/{method}/start`):
    /// the method's own input, and `otp` and `remember` beside it. A method that is not known, or that
    /// does not start with credentials, is a 404.
    pub async fn sign_in_with_method(
        &self,
        id: &str,
        input: &Value,
        (otp, remember): (Option<&str>, bool),
        from: Origin,
    ) -> ApiResult<Tokens> {
        let Some(method) = self.method(id).filter(|m| m.flow() == Flow::Credentials) else {
            return Err(ApiError::RouteNotFound(format!(
                "There is no sign-in method \"{id}\" that starts with credentials.",
                id = told(id)
            )));
        };
        let extras = Extras {
            otp,
            remember,
            kept: None,
        };
        self.sign_in_by(method, input, extras, from).await
    }

    /// Finish a method that sends the person away and takes them back (`/auth/{method}/callback`).
    pub async fn complete_with_method(
        &self,
        id: &str,
        input: &Value,
        (otp, remember): (Option<&str>, bool),
        from: Origin,
    ) -> ApiResult<Tokens> {
        let method = self.known_method(id)?;
        let env = Env { users: &self.users };
        match method.complete(env, input).await {
            Ok(proof) => {
                let who = proof.email.clone().unwrap_or_default();
                let extras = Extras {
                    otp,
                    remember,
                    kept: None,
                };
                self.finish_sign_in(method, proof, &who, extras, from).await
            }
            Err(refusal) => Err(self.refused(refusal, "", (&from, None)).await),
        }
    }

    /// Set a method up for the signed-in person (`/auth/{method}/enrol`).
    pub async fn enrol_method(&self, id: &str, input: &Value, acc: &Caller) -> ApiResult<()> {
        if acc.user.is_none() {
            return Err(ApiError::forbidden());
        }
        let method = self.known_method(id)?;
        method.enrol(Env { users: &self.users }, input).await
    }

    /// The proof of `method` and what follows it, for [`AuthService::sign_in_by`].
    pub(super) async fn prove_and_finish(
        &self,
        method: &'static dyn AuthMethod,
        input: &Value,
        (who, extras): (&str, Extras<'_>),
        from: Origin,
    ) -> ApiResult<Tokens> {
        let env = Env { users: &self.users };
        let proof = match method.start(env, input).await {
            Ok(Step::Done(proof)) => *proof,
            Ok(_) => {
                return Err(ApiError::invalid_payload(
                    "This sign-in method does not finish in one step.",
                ))
            }
            Err(refusal) => return Err(self.refused(refusal, who, (&from, extras.kept)).await),
        };
        let user = proof.account.clone();
        let tokens = self
            .finish_sign_in(method, proof, who, extras, from)
            .await?;
        if let Some(user) = &user {
            method.after_sign_in(env, input, user).await;
        }
        Ok(tokens)
    }

    /// What a refusal of a method answers, after it is recorded.
    async fn refused(
        &self,
        refusal: Refusal,
        who: &str,
        (from, kept): (&Origin, Option<&Kept>),
    ) -> ApiError {
        match refusal {
            Refusal::Rejected { reason, user } => {
                self.rejected_in(reason, who, user.as_deref(), (from, kept))
                    .await;
                ApiError::invalid_credentials()
            }
            Refusal::Failed(e) => e,
            Refusal::Unsupported(what) => {
                ApiError::RouteNotFound(format!("This sign-in method {what}."))
            }
        }
    }

    /// What follows a proof, whatever the method: the second factor, the record, the notice and the session.
    pub(super) async fn finish_sign_in(
        &self,
        method: &'static dyn AuthMethod,
        proof: Proof,
        who: &str,
        extras: Extras<'_>,
        from: Origin,
    ) -> ApiResult<Tokens> {
        let Some(user) = proof.account else {
            return Err(ApiError::invalid_credentials());
        };
        // A locked account answers like a wrong password, before the second factor, so a correct password
        // does not show that the account exists (account lock, issue #283).
        if self.is_locked(&user) {
            self.rejected_in("account_locked", who, Some(&user), (&from, extras.kept))
                .await;
            return Err(ApiError::invalid_credentials());
        }
        let factor = if method.covers_second_factor() || proof.second_factor_done {
            None
        } else {
            self.second_factor(&user, who, extras, &from).await?
        };
        // What proved who this is, written with the entry (ASVS V16.3.1: the type of authentication and the
        // factors used): "password", "password+totp" or "password+recovery_code".
        let mut how = proof.amr;
        how.extend(factor);
        let proven = (how, proof.identity.as_ref());
        self.issue_after_proof(&user, proven, who, extras.remember, from)
            .await
    }

    /// The record and the session of a person who has proved who they are as the account needs (the proof and the factors in `how`,
    /// and the `identity` of a provider's sign-in, which is linked and used only from here on: issue #1326).
    /// Every sign-in ends here, so here a person whose role may not be used from their address is refused (issue #1173), after
    /// the proof: nobody else learns that the account has such a role.
    pub(super) async fn issue_after_proof(
        &self,
        user: &User,
        (how, identity): (Vec<&'static str>, Option<&ProviderIdentity>),
        who: &str,
        remember: bool,
        from: Origin,
    ) -> ApiResult<Tokens> {
        self.check_address_of(&user.id, from.ip.as_deref()).await?;
        if let Some(identity) = identity {
            self.use_identity(user, identity, &from).await?;
        }
        self.limiter.succeeded(who).await;
        self.note_device(user, &from).await;
        let actor = Caller {
            user: Some(user.id.clone()),
            roles: vec![],
            superuser: false,
            ip: from.ip.clone(),
            request: from.request.clone(),
            token: None,
            session: None,
            two_factor_pending: false,
            agent: from.user_agent.clone(),
            token_person: None,
            held: vec![],
        };
        let mut audit = Audit::new(&actor, "login", "users", &user.id);
        audit.after = Some(json!({ "factors": how.join("+") }));
        self.users.record_login(&user.id, audit).await?;
        self.written().await;
        self.issue(user, Seed::new(&from, remember)).await
    }

    /// The code of an account that has two-factor sign-in on: the id of the factor that took it, or None for
    /// an account without two-factor sign-in.
    async fn second_factor(
        &self,
        user: &User,
        who: &str,
        extras: Extras<'_>,
        from: &Origin,
    ) -> ApiResult<Option<&'static str>> {
        if !user.totp_enabled {
            return Ok(None);
        }
        let Some(code) = extras.otp.map(str::trim).filter(|c| !c.is_empty()) else {
            return Err(ApiError::OtpRequired);
        };
        if let Some(factor) = self.verifier.accept_factor(user, code).await? {
            return Ok(Some(factor));
        }
        self.rejected_in("wrong_otp", who, Some(user), (from, extras.kept))
            .await;
        Err(ApiError::InvalidOtp)
    }

    /// Whether the method has a flow that starts with credentials (so `/auth/{method}/start` is a sign-in).
    pub fn starts_with_credentials(&self, id: &str) -> bool {
        self.method(id)
            .is_some_and(|m| m.flow() == Flow::Credentials)
    }
}
