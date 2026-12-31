//! The access part of the model export (issue #1408): the roles, access policies and grants of one moment, so every grant a role manager
//! exports belongs to a role or policy of the same export.

use super::access_policies::all_with_roles;
use super::grants::grants_seen;
use super::{AccessPolicyWithRoles, RoleService, RoleWithMembers};
use crate::shared::crud::CrudService;
use headla_core::*;

/// The roles, access policies and grants a caller may export. Only the members of the roles are read after that moment.
#[derive(Debug, Default)]
pub struct ExportedAccess {
    pub roles: Vec<RoleWithMembers>,
    pub policies: Vec<AccessPolicyWithRoles>,
    pub grants: Vec<Grant>,
}

impl RoleService {
    /// What `acc` may see of the access, from one look at the permissions. Someone who manages no roles gets no roles and no policies,
    /// and only the grants they hold (see [`RoleService::grants`]). That is no error; a failed read is one.
    pub async fn exported_access(&self, acc: &Caller) -> ApiResult<ExportedAccess> {
        let a = self.access().await?;
        let mut out = ExportedAccess {
            grants: grants_seen(&a, acc),
            ..Default::default()
        };
        if a.can(acc, "headla:roles", "select") {
            out.roles = self.all_with_members(&a).await?;
            out.policies = all_with_roles(&a);
        }
        Ok(out)
    }
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod tests;
