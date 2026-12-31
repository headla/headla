//! Which account a provider's person is (issue #127): the one they are linked to, one that a verified address links them to, or a new one
//! made for them when the project allows it (with the role the administrator chose, from an allowed domain). Every link and every new
//! account is a security event, and a link is told to the person by email.

use super::engine::actor;
use super::oidc::Verified;
use super::ProviderConfig;
use crate::auth::network::check_address;
use crate::auth::{AuthService, Origin};
use crate::shared::crud::CrudService;
use crate::shared::saved::save_permissions;
use crate::users::account_of;
use headla_core::auth::identity::{may_sign_up, resolve, ByEmail, Claim, Outcome, SignUpRefusal};
use headla_core::*;
use serde_json::json;

impl AuthService {
    /// The account a provider's person is: the one they are linked to, one that can be linked by a verified address, or a new one; and
    /// whether the link is still to be made. It is not made here, before the sign-in is known to be allowed (issue #1326).
    pub(super) async fn account_for(
        &self,
        cfg: &ProviderConfig,
        (verified, key): (&Verified, &str),
        from: &Origin,
    ) -> ApiResult<(User, bool)> {
        let id = cfg.id.as_str();
        let owner = self.providers.identities.owner(id, key).await?;
        let email = verified.email.clone().unwrap_or_default();
        let by_email = match (&owner, email.is_empty()) {
            (None, false) => self.users.by_email(&email).await?,
            _ => None,
        };
        let claim = Claim {
            email: verified.email.as_deref(),
            email_verified: verified.email_verified,
        };
        let administrator = match &by_email {
            Some(u) => self.is_administrator(&u.id).await?,
            None => false,
        };
        let found = by_email.as_ref().map(|u| ByEmail {
            id: &u.id,
            verified: u.email_verified,
            administrator,
        });
        Ok(match resolve(owner.as_deref(), found, claim) {
            Outcome::SignIn(uid) => (self.signs_in(uid).await?, false),
            Outcome::LinkAndSignIn(uid) => (self.signs_in(uid).await?, true),
            Outcome::SignUp => (self.sign_up(cfg, (verified, key), from).await?, false),
            Outcome::LinkFromAccount => {
                return Err(ApiError::ForbiddenBecause(
                    "An account with this email address exists. Sign in to it first, then link this provider from your profile.".into(),
                ))
            }
            Outcome::NoEmail => {
                return Err(ApiError::ForbiddenBecause("The provider gave no email address, so an account cannot be found or made.".into()))
            }
        })
    }

    /// Does the account `id` hold an administrator's role now?
    pub(super) async fn is_administrator(&self, id: &str) -> ApiResult<bool> {
        let roles = self.users.roles(id).await?;
        Ok(self.access().await?.any_superuser(&roles))
    }

    /// The account `id` that a provider's person leads to.
    async fn signs_in(&self, id: &str) -> ApiResult<User> {
        let found = account_of(&*self.users, id).await?;
        found.ok_or_else(ApiError::forbidden)
    }

    /// Make the account of a person who signed in with a provider and has none: when the project allows it, from an allowed domain,
    /// with the role the administrator chose, and a password they do not have (they can add one later). Nothing is made for a person
    /// at an address that role may not be used from (issue #1255).
    async fn sign_up(
        &self,
        cfg: &ProviderConfig,
        (v, key): (&Verified, &str),
        from: &Origin,
    ) -> ApiResult<User> {
        let email = v.email.clone().unwrap_or_default();
        let may = may_sign_up(
            cfg.signup_enabled,
            &cfg.allowed_domains,
            (&email, v.email_verified),
        );
        if let Err(why) = may {
            let message = match why {
                SignUpRefusal::Closed => "Signing up with this provider is not turned on. Ask an administrator for an invitation.",
                SignUpRefusal::Domain => "Accounts can be made only for email addresses of certain domains.",
                SignUpRefusal::Unverified => "The provider did not say that the email address is verified, so an account cannot be made.",
            };
            return Err(ApiError::ForbiddenBecause(message.into()));
        }
        let email = crate::shared::address::normalize_email(&email)?;
        let user = new_person(v, email);
        let roles = if cfg.signup_role.is_empty() {
            vec![]
        } else {
            vec![cfg.signup_role.clone()]
        };
        let joining = Caller {
            roles: roles.clone(),
            ..actor(None, from)
        };
        check_address(&*self.access().await?, &joining)?;
        let mut audit = Audit::new(
            &actor(Some(&user.id), from),
            "identity_signed_up",
            "users",
            &user.id,
        );
        audit.after = Some(json!({"provider": cfg.id, "role": cfg.signup_role, "roles": roles}));
        let (users, new) = (self.users.clone(), user.clone());
        save_permissions(
            &self.ctx,
            async move { users.insert(&new, &roles, audit).await },
        )
        .await?;
        self.add_identity(&user, (&cfg.id, key, &user.email), "signup", from)
            .await?;
        Ok(user)
    }

    /// Link a provider's person to an account and record it (a security event): `how` says why (`email`, `signup`, `profile`).
    pub(super) async fn add_identity(
        &self,
        user: &User,
        (provider, key, email): (&str, &str, &str),
        how: &str,
        from: &Origin,
    ) -> ApiResult<()> {
        let mut audit = Audit::new(
            &actor(Some(&user.id), from),
            "identity_linked",
            "users",
            &user.id,
        );
        audit.after = Some(json!({"provider": provider, "how": how}));
        if how != "signup" {
            self.attach_method_notice(user, ("added", provider), from, &mut audit)
                .await;
        }
        self.providers
            .identities
            .add((&user.id, provider, key), email, audit)
            .await?;
        self.written().await;
        Ok(())
    }
}

/// The person a provider's answer describes, with the address `email`: active, and without a password.
fn new_person(v: &Verified, email: String) -> User {
    let (first_name, last_name) = split_person_name(v.name.as_deref().unwrap_or_default());
    User {
        id: uuid_text(),
        email,
        first_name,
        last_name,
        status: "active".into(),
        email_verified: true,
        ..User::default()
    }
}

fn uuid_text() -> String {
    headla_core::Key::random().to_string()
}
