//! UserService: accounts and their roles. At least one active administrator always remains: the user repository
//! refuses, in the transaction of the change, a change or removal that leaves none (issue #508).

mod account;
mod build;
pub(crate) mod lock;
mod own_session;
mod person;
mod preferences;
mod profile;
mod seen;

pub use account::{confirm_email_link, AccountService};
pub(crate) use build::{build, build_account};
pub(crate) use membership::{check_account, check_sign_in};
pub use own_session::OwnSession;
pub(crate) use person::{account_of, person};
pub use profile::Me;

use crate::auth::hash_password;
use crate::auth::onetime::OneTime;
use crate::auth::password_check::{check, roles_require_two_factor, PasswordFor};
use crate::shared::address::normalize_email;
use crate::shared::context::Context;
use crate::shared::crud::CrudService;
use crate::shared::saved::save_permissions;
use headla_core::*;
use headla_db::{
    Checked, OneTimeRepository, Raise, SessionRepository, SettingsRepository, UserRepository,
};
use headla_events::{names, Event};
use membership::check_roles;
use std::sync::Arc;

/// A user with the roles they hold.
#[derive(Debug, Default)]
pub struct UserWithRoles {
    pub user: User,
    pub roles: Vec<String>,
    /// When the account lock ends (Unix seconds), while it is in force; None when the account is not locked.
    pub locked_until: Option<i64>,
    /// The fields the caller may read; None: all of them. The value of any other field is empty here (`limited_to`, issue #1142).
    pub(crate) fields: Option<Vec<String>>,
}

/// One column of the user list, for sorting. None of them is a role, so the list is cut into pages before the roles are read.
fn sort_key(u: &User, key: &str) -> SortKey {
    match key {
        "email" => SortKey::text(&u.email),
        "first_name" => SortKey::opt_text(Some(&u.first_name)),
        "last_name" => SortKey::opt_text(Some(&u.last_name)),
        "status" => SortKey::text(&u.status),
        _ => SortKey::opt_text(u.last_access.as_deref()),
    }
}

/// A change to a user; None leaves a value as it is.
#[derive(Default, Clone)]
pub struct UserPatch {
    pub first_name: Option<String>,
    pub last_name: Option<String>,
    pub email: Option<String>,
    pub password: Option<String>,
    /// Another role set or status is only for callers who manage users.
    pub roles: Option<Vec<String>>,
    pub status: Option<String>,
}

/// A new user.
pub struct NewUser {
    pub email: String,
    pub password: String,
    pub first_name: String,
    pub last_name: String,
    pub roles: Vec<String>,
}

pub struct UserService {
    ctx: Arc<Context>,
    users: Arc<dyn UserRepository>,
    sessions: Arc<dyn SessionRepository>,
    settings: Arc<dyn SettingsRepository>,
    one_time: OneTime,
}

impl CrudService for UserService {
    fn ctx(&self) -> &Context {
        &self.ctx
    }
}

/// The event for a committed change of one user.
pub(crate) fn user_event(name: &str, id: &str, who: &Caller) -> Event {
    Event::user(name, id, (who.user.clone(), who.request.clone()))
}

impl UserService {
    pub fn new(
        ctx: Arc<Context>,
        users: Arc<dyn UserRepository>,
        sessions: Arc<dyn SessionRepository>,
        settings: Arc<dyn SettingsRepository>,
        one_time: Arc<dyn OneTimeRepository>,
    ) -> UserService {
        UserService {
            ctx,
            users,
            sessions,
            settings,
            one_time: OneTime::new(one_time),
        }
    }

    /// The project's settings as they are now.
    pub(crate) async fn settings_now(&self) -> ApiResult<Settings> {
        self.settings.get().await
    }

    async fn with_roles(&self, user: User) -> UserWithRoles {
        let roles = self.users.roles(&user.id).await.unwrap_or_default();
        let now = (self.ctx.clock)();
        let locked = headla_core::auth::account_lock::lock_left(user.locked_until, now) > 0;
        UserWithRoles {
            locked_until: locked.then_some(user.locked_until),
            user,
            roles,
            fields: None,
        }
    }

    /// A user without a permission check, for the server's own use: an answer shows what `seen` gives.
    pub async fn find(&self, id: &str) -> ApiResult<UserWithRoles> {
        let u = self.users.get(id).await?.ok_or_else(ApiError::forbidden)?;
        Ok(self.with_roles(u).await)
    }

    pub async fn create(&self, new: NewUser, acc: &Caller) -> ApiResult<String> {
        self.create_with(new, acc, true).await
    }

    /// A demo login: the password rules are not applied again here (a random demo password
    /// and one chosen with `HEADLA_DEMO_PASSWORD` are checked against them when they are made;
    /// tests seed short ones on purpose). Real accounts always follow the policy.
    pub(crate) async fn create_demo(&self, new: NewUser, acc: &Caller) -> ApiResult<String> {
        self.create_with(new, acc, false).await
    }

    async fn create_with(&self, new: NewUser, acc: &Caller, policy: bool) -> ApiResult<String> {
        let a = self.access().await?;
        a.require_fields(acc, ("headla:users", "insert"), &new.fields())?;
        let email = normalize_email(&new.email)?;
        let names = person::checked_names(&new.first_name, &new.last_name)?;
        if policy {
            let two_factor = roles_require_two_factor(&self.ctx, &new.roles).await?;
            let who = PasswordFor {
                email: &email,
                first_name: &names.0,
                last_name: &names.1,
                two_factor,
            };
            check(&self.ctx, &self.settings.get().await?, &new.password, &who).await?;
        }
        let roles = check_roles(&a, acc, &[], &new.roles)?;
        let user = person(email, names, hash_password(&new.password).await?, "active");
        let audit = membership::joined(Audit::new(acc, "create", "users", &user.id), &roles);
        self.store_new(user, &roles, audit, acc).await
    }

    /// Store a new person with their roles and the entry `audit`, which carries the created event, and announce them.
    async fn store_new(
        &self,
        user: User,
        roles: &[String],
        mut audit: Audit,
        acc: &Caller,
    ) -> ApiResult<String> {
        self.carry(&mut audit, names::USER_CREATED);
        let (users, id, roles) = (self.users.clone(), user.id.clone(), roles.to_vec());
        save_permissions(&self.ctx, async move {
            users.insert(&user, &roles, audit).await
        })
        .await?;
        self.announce(user_event(names::USER_CREATED, &id, acc));
        Ok(id)
    }

    /// Change a user. The answer says whether the caller's own session needs new tokens (they changed their own roles); it
    /// must reach the caller through `AuthService::renew_own`.
    pub async fn update(&self, id: &str, p: &UserPatch, acc: &Caller) -> ApiResult<OwnSession> {
        let a = self.access().await?;
        let own = acc.user.as_deref() == Some(id);
        let manage = a.can(acc, "headla:users", "update");
        if manage {
            a.require_fields(acc, ("headla:users", "update"), &p.fields(own))?;
        } else if !own {
            return Err(ApiError::forbidden());
        }
        let old = self.users.get(id).await?.ok_or_else(ApiError::forbidden)?;
        // Before anything of the change is checked or hashed: the refusal says who may change the account (#1129, #1232).
        let old_roles = self.users.roles(id).await?;
        if !manage {
            // The refusal a limited grant gives for a field outside its list.
            if let Some(field) = membership::managed_change(&a, (&old, &old_roles), p) {
                return Err(headla_access::column_forbidden(field, "headla:users"));
            }
        }
        let new_set = membership::touches_roles(&a, &old_roles, p);
        let checked = if new_set || membership::touches_account(&old, p) {
            check_account(&a, acc, (id, &old_roles))?
        } else {
            Checked::AnyRoles
        };
        if membership::touches_sign_in(&old, p) {
            check_sign_in(&a, acc, &old_roles)?;
        }
        let mut u = old.clone();
        self.apply_own(&mut u, p, own).await?;
        let new_roles = if manage {
            Self::apply_managed((&a, acc), &old_roles, &mut u, p)?
        } else {
            None
        };
        let roles = (old_roles.as_slice(), new_roles.as_deref());
        // A new password set by an administrator, an account that stops being active, or a new role set ends every session
        // of the person through the token version, raised in the transaction of the change: their access tokens are refused
        // and their refresh tokens no longer renew (#573, #574); removing the rows is cleanup.
        let ends = own_session::ends_sessions((&old, &u), p.password.is_some(), roles);
        let raise = if ends { Raise::EndAll } else { Raise::No };
        let audit = self.audit_of(acc, ("update", "users", id), names::USER_UPDATED);
        let audit = membership::changed(audit, &old_roles, new_roles.as_deref());
        let saved = self
            .save((&old, &u), (roles, checked), raise, audit, acc)
            .await?;
        let own = OwnSession::after(acc, (id, &u), ends.then_some(saved.version));
        if ends {
            self.remove_ended(id, acc, own).await;
        }
        self.announce(user_event(names::USER_UPDATED, id, acc));
        Ok(own)
    }

    pub async fn delete(&self, id: &str, acc: &Caller) -> ApiResult<()> {
        let a = self.require(acc, "headla:users", "delete").await?;
        self.users.get(id).await?.ok_or_else(ApiError::forbidden)?;
        let roles = self.users.roles(id).await?;
        let checked = check_account(&a, acc, (id, &roles))?;
        let mut audit = membership::left(Audit::new(acc, "delete", "users", id), &roles);
        self.carry(&mut audit, names::USER_DELETED);
        let (users, gone) = (self.users.clone(), id.to_string());
        save_permissions(&self.ctx, async move {
            users.delete(&gone, &checked, audit).await
        })
        .await?;
        self.announce(user_event(names::USER_DELETED, id, acc));
        Ok(())
    }
}

mod apply;
mod debug;
mod fields;
mod invite;
mod membership;

pub use invite::Invite;

#[cfg(test)]
mod administrator_account_tests;
#[cfg(test)]
mod field_rules_new_tests;
#[cfg(test)]
mod field_rules_tests;
#[cfg(test)]
mod invite_tests;
#[cfg(test)]
mod role_rights_tests;
#[cfg(test)]
mod sign_in_rights_tests;
#[cfg(test)]
#[path = "users_tests.rs"]
mod tests;
