//! Fake role repository.

use super::{locked, push, FakeSnapshots, Log};
use async_trait::async_trait;
use headla_core::*;
use headla_db::{PolicyDelete, RoleRepository};
use std::sync::{Arc, Mutex};

/// Roles, grants and row policies are only logged (tests read the snapshot they set up); the roles that were written whole and the
/// changes of roles are kept as the service gave them.
pub struct FakeRoles {
    log: Log,
    snap: Arc<FakeSnapshots>,
    pub written: Mutex<Vec<Role>>,
    pub changes: Mutex<Vec<RolePatch>>,
    /// The roles whose members were read, so a test can prove that a page reads those of no other role.
    pub members_read: Mutex<Vec<String>>,
}

impl FakeRoles {
    pub fn new(log: Log, snap: Arc<FakeSnapshots>) -> Self {
        FakeRoles {
            log,
            snap,
            written: Mutex::default(),
            changes: Mutex::default(),
            members_read: Mutex::default(),
        }
    }
}

#[async_trait]
impl RoleRepository for FakeRoles {
    async fn upsert(&self, r: &Role, audit: Audit) -> ApiResult<()> {
        push(&self.log, audit);
        locked(&self.written)?.push(r.clone());
        Ok(())
    }
    /// Every role is there but the one with the id `gone`.
    async fn update(&self, id: &str, patch: &RolePatch, audit: Audit) -> ApiResult<bool> {
        push(&self.log, audit);
        locked(&self.changes)?.push(patch.clone());
        Ok(id != "gone")
    }
    async fn delete(&self, _id: &str, audit: Audit) -> ApiResult<Vec<headla_db::Raised>> {
        push(&self.log, audit);
        Ok(vec![])
    }
    /// The people who hold the role in the snapshot.
    async fn members(&self, id: &str) -> ApiResult<Vec<String>> {
        locked(&self.members_read)?.push(id.into());
        let held = locked(&self.snap.snap)?.user_roles.clone();
        let of_role = held.into_iter().filter(|m| m.role_id == id);
        Ok(of_role.map(|m| m.user_id).collect())
    }
    async fn replace_grant(
        &self,
        _g: &Grant,
        effect: Option<&str>,
        _presets: PresetSource,
        audit: Audit,
    ) -> ApiResult<Option<i64>> {
        push(&self.log, audit);
        Ok(effect.map(|_| 1))
    }
    async fn save_row_policy(
        &self,
        id: Option<i64>,
        _p: &RowPolicy,
        mut audit: Audit,
    ) -> ApiResult<i64> {
        audit.item.get_or_insert_with(|| "1".into());
        push(&self.log, audit);
        Ok(id.unwrap_or(1))
    }
    async fn delete_row_policy(&self, id: i64, audit: Audit) -> ApiResult<bool> {
        push(&self.log, audit);
        Ok(id == 1)
    }
    async fn insert_access_policy(&self, _p: &AccessPolicy, audit: Audit) -> ApiResult<()> {
        push(&self.log, audit);
        Ok(())
    }
    /// The policy of the snapshot with the change; the one with the id `gone` is not there.
    async fn update_access_policy(
        &self,
        id: &str,
        patch: &AccessPolicyPatch,
        audit: Audit,
    ) -> ApiResult<Option<AccessPolicy>> {
        push(&self.log, audit);
        let stored = locked(&self.snap.snap)?.policies.clone();
        let stored = stored.into_iter().find(|p| p.id == id && id != "gone");
        Ok(stored.map(|p| AccessPolicy {
            name: patch.name.clone().unwrap_or(p.name),
            description: patch.description.clone().unwrap_or(p.description),
            ..p
        }))
    }
    /// The one with the id `gone` is not there, and one that a role of the snapshot has stays, as in the database.
    async fn delete_access_policy(&self, id: &str, audit: Audit) -> ApiResult<PolicyDelete> {
        let roles: Vec<String> = locked(&self.snap.snap)?.roles_with(id).collect();
        if !roles.is_empty() {
            return Ok(PolicyDelete::InUse(roles));
        }
        push(&self.log, audit);
        Ok(match id {
            "gone" => PolicyDelete::Missing,
            _ => PolicyDelete::Deleted,
        })
    }
    async fn attach_access_policy(&self, link: &RolePolicy, audit: Audit) -> ApiResult<bool> {
        push(&self.log, audit);
        locked(&self.snap.snap)?.role_policies.push(link.clone());
        Ok(true)
    }
    async fn detach_access_policy(&self, link: &RolePolicy, audit: Audit) -> ApiResult<bool> {
        push(&self.log, audit);
        locked(&self.snap.snap)?.role_policies.retain(|l| l != link);
        Ok(true)
    }
}

/// The person named after the role `role` holds it.
pub fn holds(role: &str) -> UserRole {
    UserRole {
        user_id: role.into(),
        role_id: role.into(),
    }
}

/// A caller who is the person of [`holds`].
pub fn member(of: &str) -> Caller {
    Caller {
        user: Some(of.into()),
        roles: vec![of.into()],
        ..Caller::anon()
    }
}
