//! RoleService: roles and their members, access policies, grants (deny beats allow) and row
//! policies. Every change rebuilds the database policies and reloads the
//! permission engine on all instances. Superuser is not a setting (issue #508): only
//! the built-in Administrator role is one, and it keeps its key and stays. Deleting a role ends the sessions of its
//! members in the same transaction (#575).

mod access_policies;
mod base;
mod change;
mod export;
mod grants;
mod members;
mod names;
mod panel;
mod policies;
mod two_factor;

use crate::auth::OwnRaise;
use crate::shared::context::Context;
use crate::shared::crud::CrudService;
use crate::shared::saved::{save_permissions, save_with_policies, Saved};
use headla_access::{check_list, Access};
use headla_core::*;
use headla_db::{Repositories, RoleRepository, SchemaRepository};
use std::future::Future;
use std::sync::Arc;

pub use change::NewRole;
pub use export::ExportedAccess;
pub use headla_core::RolePatch;
pub use members::{AccessPolicyWithRoles, RoleWithMembers};

/// What deleting a role did to the caller: `own` is set when the caller held the role in a session, which the delete
/// ended with the others; the answer renews it with [`crate::AuthService::renew_raised`]. `rebuilt` is the rebuild of the
/// database policies after the saved delete: its failure is reported after the caller's session is renewed (#748).
#[must_use]
#[derive(Debug)]
pub struct RoleDeleted {
    pub own: Option<OwnRaise>,
    pub rebuilt: ApiResult<()>,
}

/// A new role id: a random UUID (version 4) from the one key generator, like content and users (issue #450, the #286
/// decision). It shows nothing about when the role was made. Existing role ids are never rewritten.
pub fn fresh_role_id() -> String {
    Key::random().to_string()
}

pub struct RoleService {
    ctx: Arc<Context>,
    roles: Arc<dyn RoleRepository>,
    schema: Arc<dyn SchemaRepository>,
    users: Arc<dyn headla_db::UserRepository>,
}

impl CrudService for RoleService {
    fn ctx(&self) -> &Context {
        &self.ctx
    }
}

/// The role service, wired to its repositories.
pub(crate) fn build(ctx: &Arc<Context>, repos: &Repositories) -> RoleService {
    RoleService::new(
        ctx.clone(),
        repos.roles.clone(),
        repos.schema.clone(),
        repos.users.clone(),
    )
}

/// The refusal of a change the built-in Administrator role does not take.
fn administrator_stays(what: &str) -> ApiError {
    ApiError::invalid_payload(format!("The built-in Administrator role {what}."))
}

/// The answer to an id or key that names no role; an access policy is none (issue #1118).
fn no_such_role() -> ApiError {
    ApiError::not_found("There is no such role.")
}

impl RoleService {
    pub fn new(
        ctx: Arc<Context>,
        roles: Arc<dyn RoleRepository>,
        schema: Arc<dyn SchemaRepository>,
        users: Arc<dyn headla_db::UserRepository>,
    ) -> RoleService {
        RoleService {
            ctx,
            roles,
            schema,
            users,
        }
    }

    /// Save a change of the grants or rules with `save`, which gets the roles, and make the database policies again.
    async fn save<T: Send + 'static, F>(
        &self,
        save: impl FnOnce(Arc<dyn RoleRepository>) -> F,
    ) -> ApiResult<Saved<T>>
    where
        F: Future<Output = ApiResult<T>> + Send + 'static,
    {
        save_with_policies(&self.ctx, &self.schema, save(self.roles.clone())).await
    }

    /// Save a change that the database policies are not made from with `save`, which gets the roles.
    async fn save_alone<T: Send + 'static, F>(
        &self,
        save: impl FnOnce(Arc<dyn RoleRepository>) -> F,
    ) -> ApiResult<T>
    where
        F: Future<Output = ApiResult<T>> + Send + 'static,
    {
        save_permissions(&self.ctx, save(self.roles.clone())).await
    }

    pub async fn get(&self, id: &str, acc: &Caller) -> ApiResult<RoleWithMembers> {
        let a = self.require(acc, "headla:roles", "select").await?;
        let r = a.role(id).ok_or_else(no_such_role)?;
        self.with_members(&a, r).await
    }

    /// A role without a permission check (after a change the caller made).
    pub async fn find(&self, id: &str) -> ApiResult<RoleWithMembers> {
        let a = self.access().await?;
        let r = a.role(id).ok_or_else(no_such_role)?;
        self.with_members(&a, r).await
    }

    /// A new role; it gets its rights only through grants. Its people may use the admin.
    pub async fn create(&self, name: &str, description: &str, acc: &Caller) -> ApiResult<String> {
        let new = NewRole {
            name: name.into(),
            description: description.into(),
            admin_access: true,
            based_on: None,
            ip_allow: vec![],
        };
        self.create_with(&new, acc).await
    }

    /// [`RoleService::create`] with every setting a new role takes.
    pub async fn create_with(&self, new: &NewRole, acc: &Caller) -> ApiResult<String> {
        let a = self.require(acc, "headla:roles", "insert").await?;
        let mut role = Role {
            id: fresh_role_id(),
            key: None,
            name: names::of_role(&a, &new.name, None)?,
            description: new.description.clone(),
            is_superuser: false,
            require_two_factor: false,
            admin_access: new.admin_access,
            based_on: None,
            ip_allow: vec![],
        };
        if let Some(asked) = &new.based_on {
            role.based_on = base::base_for(&a, &role, Some(asked), acc)?;
        }
        role.ip_allow = check_list(&a, &new.ip_allow, &role, acc)?;
        self.insert(&role, acc).await?;
        Ok(role.id)
    }

    /// Insert a role with a fixed id, or update it (also used when seeding).
    pub async fn insert(&self, r: &Role, acc: &Caller) -> ApiResult<()> {
        let audit = Audit::new(acc, "create", "roles", &r.id);
        let role = r.clone();
        self.save_alone(|roles| async move { roles.upsert(&role, audit).await })
            .await
    }

    /// Save what `p` names, after the checks; every other value stays as it is stored, also when another request changed it meanwhile
    /// (issue #1180).
    pub async fn update(&self, id: &str, p: &RolePatch, acc: &Caller) -> ApiResult<()> {
        let a = self.require(acc, "headla:roles", "update").await?;
        let r = a.role(id).ok_or_else(no_such_role)?;
        let mut checked = p.clone();
        if let Some(name) = &p.name {
            checked.name = Some(names::of_role(&a, name, Some(r))?);
        }
        if let Some(key) = &p.key {
            checked.key = Some(self.key_for(&a, r, key)?.unwrap_or_default());
        }
        if let Some(on) = p.require_two_factor {
            self.check_two_factor_rule(r, on, acc).await?;
        }
        if let Some(on) = p.admin_access {
            panel::check_switch(r, on)?;
        }
        if let Some(list) = &p.ip_allow {
            checked.ip_allow = Some(check_list(&a, list, r, acc)?);
        }
        if let Some(asked) = &p.based_on {
            let base = base::base_for(&a, r, asked.as_deref(), acc)?;
            // The limits of the base bind the members of `r` too (issue #1197).
            let guarded = a.requires_two_factor(base.as_slice());
            self.check_two_factor_rule(r, guarded, acc).await?;
            checked.based_on = Some(base);
        }
        let audit = Audit::new(acc, "update", "roles", &r.id);
        let id = r.id.clone();
        self.save_alone(|roles| async move {
            let found = roles.update(&id, &checked, audit).await?;
            found.then_some(()).ok_or_else(no_such_role)
        })
        .await
    }

    /// The key a role keeps after a change: None removes it, a word is checked and must be free.
    fn key_for(&self, a: &Access, role: &Role, key: &str) -> ApiResult<Option<String>> {
        let key = key.trim();
        if key.is_empty() {
            if role.built_in() {
                return Err(ApiError::invalid_payload("Built-in roles keep their keys."));
            }
            if role.is_administrator() {
                return Err(administrator_stays("keeps its key"));
            }
            return Ok(None);
        }
        if role.built_in() && role.key.as_deref() != Some(key) {
            return Err(ApiError::invalid_payload("Built-in roles keep their keys."));
        }
        if role.is_administrator() && role.key.as_deref() != Some(key) {
            return Err(administrator_stays("keeps its key"));
        }
        let key = check_key(key).map_err(|m| ApiError::field("key", m))?;
        let taken = a
            .roles
            .iter()
            .any(|other| other.id != role.id && other.key.as_deref() == Some(key.as_str()));
        if taken {
            // The refusal names the field, so a form can say it next to the Key box (issue #419).
            return Err(ApiError::duplicate(
                "key",
                format!("The key \"{key}\" is already used by another role."),
            ));
        }
        Ok(Some(key))
    }

    /// Remove a role. Its members' token versions are raised in the delete's own transaction, so their sessions end
    /// even when a later step (the policy rebuild) fails.
    pub async fn delete(&self, id: &str, acc: &Caller) -> ApiResult<RoleDeleted> {
        let a = self.require(acc, "headla:roles", "delete").await?;
        let r = a.role(id).cloned().ok_or_else(no_such_role)?;
        let id = r.id.clone();
        if r.built_in() {
            return Err(ApiError::invalid_payload(
                "Built-in roles can't be deleted.",
            ));
        }
        if r.is_administrator() {
            return Err(administrator_stays("can't be deleted"));
        }
        base::is_no_base(&a, &id)?;
        let audit = Audit::new(acc, "delete", "roles", &id);
        let delete = |roles: Arc<dyn RoleRepository>| async move { roles.delete(&id, audit).await };
        let Saved {
            value: raised,
            rebuilt,
        } = self.save(delete).await?;
        // The delete is saved, so the caller's session is renewed even when the rebuild failed (#748).
        let own = raised
            .iter()
            .find(|r| acc.session.is_some() && acc.user.as_deref() == Some(r.user.as_str()))
            .map(|r| OwnRaise::new(&r.user, r.version));
        Ok(RoleDeleted { own, rebuilt })
    }
}

#[cfg(test)]
#[path = "roles_tests.rs"]
mod tests;
