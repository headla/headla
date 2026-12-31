//! What a signed-in person does with the ways to sign in to their account (issue #127): see them, link a provider, unlink one, and add
//! a password to an account a provider made. Linking and unlinking are sensitive, so the person proves who they are first (OWASP
//! Authentication Cheat Sheet, "Require Re-authentication for Sensitive Features"): with the password (or a code) when the account has
//! a password, else by signing in again with a provider the account has, which gives a ticket for a few minutes. An account never
//! loses its last way to sign in.

use super::flow::{Begun, Intent};
use crate::auth::password_check::{check, two_factor_applies, PasswordFor};
use crate::auth::reauth::{Need, Proof as Given, Reauth};
use crate::auth::{hash_password, AuthService, Origin};
use crate::shared::crud::CrudService;
use crate::shared::notice::{attach_notice, Reader};
use crate::users::account_of;
use headla_core::auth::identity::may_remove;
use headla_core::*;
use headla_db::{Basis, Consumed, Identity, PersonChange, Purpose, Raise};
use serde_json::json;

/// The answer to a first password for an account that has one, also when it was set while the new one was checked (issue #1294).
const HAS_PASSWORD: &str = "Your account has a password already: change it from your profile.";

/// What the person gives to prove who they are again: the password (or a code), or the ticket of a provider sign-in.
#[derive(Clone, Default)]
pub struct Fresh {
    pub password: String,
    pub code: String,
    pub ticket: String,
}

// The secret fields are left out: `{:?}` in a log line or a panic message must not write them.
crate::opaque_debug!(Fresh);

/// How an account signs in: whether it has a password, and the providers it is linked to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Methods {
    pub has_password: bool,
    pub providers: Vec<Identity>,
}

/// Refuse a ticket that does not prove a new provider sign-in of `user` (`found`: what is stored for it).
fn proves(found: Option<Consumed>, user: &User) -> ApiResult<()> {
    match found {
        Some(c) if c.purpose == Purpose::Fresh && c.user_id == user.id => Ok(()),
        _ => Err(ApiError::ForbiddenBecause(
            "Sign in with your provider again to continue.".into(),
        )),
    }
}

impl AuthService {
    /// The ways the signed-in person can sign in.
    pub async fn sign_in_methods(&self, acc: &Caller) -> ApiResult<Methods> {
        let id = acc.user.as_deref().ok_or_else(ApiError::forbidden)?;
        let user = account_of(&*self.users, id)
            .await?
            .ok_or_else(ApiError::forbidden)?;
        Ok(Methods {
            has_password: user.has_password(),
            providers: self.providers.identities.of_user(id).await?,
        })
    }

    /// The signed-in person, once they proved who they are again as their account allows.
    async fn confirm_fresh(&self, acc: &Caller, proof: &Fresh) -> ApiResult<User> {
        let id = acc.user.as_deref().ok_or_else(ApiError::forbidden)?;
        let user = account_of(&*self.users, id)
            .await?
            .ok_or_else(ApiError::forbidden)?;
        if !proof.ticket.is_empty() {
            proves(self.one_time.consume_full(&proof.ticket).await?, &user)?;
            return Ok(user);
        }
        if user.has_password() {
            let reauth = Reauth::new(
                self.users.clone(),
                self.verifier.clone(),
                self.limiter.clone(),
            );
            let given = Given {
                password: &proof.password,
                code: &proof.code,
            };
            return reauth.confirm(acc, given, Need::PasswordOrCode).await;
        }
        Err(ApiError::ForbiddenBecause(
            "Sign in with one of your providers again to continue.".into(),
        ))
    }

    /// Start linking a provider (after the person proved who they are again): the address to send them to.
    pub async fn start_link(&self, acc: &Caller, id: &str, proof: &Fresh) -> ApiResult<Begun> {
        self.provider(id).await?;
        self.confirm_fresh(acc, proof).await?;
        self.begin_provider(id, Intent::Link, Some(acc), true).await
    }

    /// Start proving again with a provider the account has: the address to send the person to.
    pub async fn start_fresh(&self, acc: &Caller, id: &str) -> ApiResult<Begun> {
        self.begin_provider(id, Intent::Fresh, Some(acc), true)
            .await
    }

    /// Unlink a provider (after the person proved who they are again); never the last way to sign in.
    pub async fn unlink(
        &self,
        acc: &Caller,
        identity: i64,
        proof: &Fresh,
        from: Origin,
    ) -> ApiResult<()> {
        let user = self.confirm_fresh(acc, proof).await?;
        let linked = self.providers.identities.of_user(&user.id).await?;
        let Some(found) = linked.iter().find(|i| i.id == identity) else {
            return Err(ApiError::not_found("There is no such sign-in method."));
        };
        let last = || {
            ApiError::conflict(
                "That is your last way to sign in. Add a password or link another provider first.",
            )
        };
        if !may_remove(user.has_password(), linked.len()) {
            return Err(last());
        }
        let who = Caller {
            ip: from.ip.clone(),
            agent: from.user_agent.clone(),
            request: from.request.clone(),
            ..acc.clone()
        };
        let mut audit = Audit::new(&who, "identity_unlinked", "users", &user.id);
        audit.before = Some(json!({"provider": found.provider}));
        self.attach_method_notice(&user, ("removed", &found.provider), &from, &mut audit)
            .await;
        if !self
            .providers
            .identities
            .remove(&user.id, identity, audit)
            .await?
        {
            return Err(last());
        }
        self.written().await;
        Ok(())
    }

    /// Add a password to an account a provider made (the person signed in with the provider again: that is the ticket).
    pub async fn add_password(&self, acc: &Caller, ticket: &str, password: &str) -> ApiResult<()> {
        let id = acc.user.as_deref().ok_or_else(ApiError::forbidden)?;
        let user = account_of(&*self.users, id)
            .await?
            .ok_or_else(ApiError::forbidden)?;
        if user.has_password() {
            return Err(ApiError::conflict(HAS_PASSWORD));
        }
        // Looked at first, so a ticket that proves nothing costs no hash (issue #1607), and used up only below.
        proves(self.one_time.peek(ticket).await?, &user)?;
        let settings = self.settings.get().await?;
        let two_factor = two_factor_applies(&self.ctx, &user).await?;
        check(
            &self.ctx,
            &settings,
            password,
            &PasswordFor::of(&user, two_factor),
        )
        .await?;
        let proof = Fresh {
            ticket: ticket.to_string(),
            ..Fresh::default()
        };
        // Hashed before the ticket is used up: a busy server (issue #1492) must not cost the person their ticket.
        let hash = hash_password(password).await?;
        self.confirm_fresh(acc, &proof).await?;
        let mut audit = Audit::new(acc, "password_added", "users", id);
        self.attach_changed_notice(&user, &mut audit).await;
        let change = PersonChange {
            password_hash: Some(&hash),
            ..PersonChange::of(id)
        };
        let basis = Basis::NoPassword;
        let saved = self
            .users
            .update_if(&change, basis, Raise::No, audit)
            .await?;
        // Somebody set a password since the account was read (issue #1294).
        saved.ok_or_else(|| ApiError::conflict(HAS_PASSWORD))?;
        self.password_lifted(&user, acc, "password_added").await;
        self.written().await;
        Ok(())
    }

    /// The notice that a way to sign in was added or removed, stored with the change (best effort: a change never fails for it).
    pub(super) async fn attach_method_notice(
        &self,
        user: &User,
        (what, provider): (&str, &str),
        from: &Origin,
        audit: &mut Audit,
    ) {
        let label = self
            .method(provider)
            .map_or(provider.to_string(), |m| m.meta().label.to_string());
        let ip = from.ip.as_deref().unwrap_or("unknown");
        let vars = [("what", what), ("provider", label.as_str()), ("ip", ip)];
        let to = (Reader::of(user), "sign_in_method_changed");
        let built = attach_notice(
            (self.ctx.as_ref(), self.settings.as_ref()),
            audit,
            to,
            &vars,
        )
        .await;
        if let Err(e) = built {
            tracing::warn!(error = %e, "could not build the notice about a sign-in method");
        }
    }
}
