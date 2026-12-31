//! RoleService access policies (issue #1118): a named set of permissions, stored next to the roles and reached only here. Each route
//! needs its privilege on `headla:roles`. A policy holds grants and row policies like a role (issue #1182), and the members of every
//! role it is attached to hold them too (issue #1327): `attach_access_policy` and `detach_access_policy` (issue #1368).

use super::{fresh_role_id, names, no_such_role, AccessPolicyWithRoles, RoleService};
use crate::shared::crud::CrudService;
use headla_access::Access;
use headla_core::items::told_names;
use headla_core::*;
use headla_db::{PolicyDelete, RoleRepository};
use std::sync::Arc;

/// The collection name of the activity entries of the policies.
const LOGGED: &str = "access_policies";

fn missing() -> ApiError {
    ApiError::not_found("There is no such access policy.")
}

fn found(a: &Access, id: &str) -> ApiResult<AccessPolicy> {
    a.policies
        .iter()
        .find(|p| p.id == id)
        .cloned()
        .ok_or_else(missing)
}

/// Every access policy of `a` with the roles that have it, by name.
pub(super) fn all_with_roles(a: &Access) -> Vec<AccessPolicyWithRoles> {
    let all = a.policies.iter().cloned();
    all.map(|p| with_roles(a, p)).collect()
}

fn with_roles(a: &Access, policy: AccessPolicy) -> AccessPolicyWithRoles {
    AccessPolicyWithRoles {
        roles: a.roles_with(&policy.id).collect(),
        policy,
    }
}

/// Refuse a role that takes no policy: a built-in one or an administrator.
fn takes_policies(role: &Role) -> ApiResult<()> {
    let why = if role.id == ANON_ROLE {
        "The public role takes no access policy: give it its permissions itself."
    } else if role.built_in() {
        "The signed-in role takes no access policy: give it its permissions itself."
    } else if role.is_superuser || role.is_administrator() {
        "The Administrator role takes no access policy: it may do everything."
    } else {
        return Ok(());
    };
    Err(ApiError::not_applicable("access_policies", why))
}

/// The refusal of a delete that removed nothing. The roles that have the policy are named: with it, a deny it holds would stop to count
/// without a word.
fn removed(done: PolicyDelete) -> ApiResult<()> {
    let roles = match done {
        PolicyDelete::Deleted => return Ok(()),
        PolicyDelete::Missing => return Err(missing()),
        PolicyDelete::InUse(roles) => roles,
    };
    Err(ApiError::conflict(format!(
        "This access policy can't be deleted: it is attached to roles ({}). Detach it first.",
        told_names(&roles)
    )))
}

impl RoleService {
    /// Every access policy, by name.
    pub async fn access_policies(&self, acc: &Caller) -> ApiResult<Vec<AccessPolicyWithRoles>> {
        let a = self.require(acc, "headla:roles", "select").await?;
        Ok(all_with_roles(&a))
    }

    pub async fn access_policy(&self, id: &str, acc: &Caller) -> ApiResult<AccessPolicyWithRoles> {
        let a = self.require(acc, "headla:roles", "select").await?;
        Ok(with_roles(&a, found(&a, id)?))
    }

    /// A new policy, with no permissions.
    pub async fn create_access_policy(
        &self,
        name: &str,
        description: &str,
        acc: &Caller,
    ) -> ApiResult<AccessPolicyWithRoles> {
        let a = self.require(acc, "headla:roles", "insert").await?;
        let policy = AccessPolicy {
            id: fresh_role_id(),
            name: names::of_policy(&a, name, None)?,
            description: description.into(),
        };
        let audit = Audit::new(acc, "create", LOGGED, &policy.id);
        let made = policy.clone();
        self.save_alone(|roles| async move { roles.insert_access_policy(&made, audit).await })
            .await?;
        Ok(AccessPolicyWithRoles {
            policy,
            roles: vec![],
        })
    }

    /// Save what `patch` names; the other value stays as it is stored, also when another request changed it meanwhile (issue #1180).
    /// Answers the policy as it is stored after the change.
    pub async fn update_access_policy(
        &self,
        id: &str,
        patch: &AccessPolicyPatch,
        acc: &Caller,
    ) -> ApiResult<AccessPolicyWithRoles> {
        let a = self.require(acc, "headla:roles", "update").await?;
        let current = found(&a, id)?;
        let mut checked = patch.clone();
        if let Some(name) = &patch.name {
            checked.name = Some(names::of_policy(&a, name, Some(&current))?);
        }
        let audit = Audit::new(acc, "update", LOGGED, id);
        let id = id.to_string();
        let save = |roles: Arc<dyn RoleRepository>| async move {
            let saved = roles.update_access_policy(&id, &checked, audit).await?;
            saved.ok_or_else(missing)
        };
        let policy = self.save_alone(save).await?;
        Ok(with_roles(&*self.access().await?, policy))
    }

    /// Attach the access policy `policy` (an id) to the role `role` (an id or key), whose members have its permissions from the next
    /// request on. The database policies stay as they are: they name the policy already. An attached one stays attached.
    pub async fn attach_access_policy(
        &self,
        role: &str,
        policy: &str,
        acc: &Caller,
    ) -> ApiResult<()> {
        self.save_link(role, policy, true, acc).await
    }

    /// Detach it again; one that is not attached is no fault.
    pub async fn detach_access_policy(
        &self,
        role: &str,
        policy: &str,
        acc: &Caller,
    ) -> ApiResult<()> {
        self.save_link(role, policy, false, acc).await
    }

    /// Store the link of `role` and `policy`, or remove it. The entry of the role in the activity log keeps which policy it was.
    async fn save_link(
        &self,
        role: &str,
        policy: &str,
        attached: bool,
        acc: &Caller,
    ) -> ApiResult<()> {
        let a = self.require(acc, "headla:roles", "update").await?;
        let role = a.role(role).ok_or_else(no_such_role)?;
        takes_policies(role)?;
        let AccessPolicy { id, name, .. } = found(&a, policy)?;
        let logged = serde_json::json!({ "access_policy": { "id": id, "name": name } });
        let link = RolePolicy {
            role_id: role.id.clone(),
            policy_id: id,
        };
        let mut audit = Audit::new(acc, "update", "roles", &link.role_id);
        if attached {
            audit.after = Some(logged);
        } else {
            audit.before = Some(logged);
        }
        self.save_alone(|roles| async move {
            if attached {
                roles.attach_access_policy(&link, audit).await?;
            } else {
                roles.detach_access_policy(&link, audit).await?;
            }
            Ok(())
        })
        .await
    }

    /// Remove a policy with its grants and row policies, then build the database policies again. Refused while a role has it.
    pub async fn delete_access_policy(&self, id: &str, acc: &Caller) -> ApiResult<()> {
        let a = self.require(acc, "headla:roles", "delete").await?;
        found(&a, id)?;
        let audit = Audit::new(acc, "delete", LOGGED, id);
        let id = id.to_string();
        let delete = |roles: Arc<dyn RoleRepository>| async move {
            removed(roles.delete_access_policy(&id, audit).await?)
        };
        self.save(delete).await?.with_policies()
    }
}

#[cfg(test)]
#[path = "access_policies_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "attached_tests.rs"]
mod attached_tests;
