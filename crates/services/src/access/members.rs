//! A role with its members and access policies, as the role list shows and sorts it, the list itself, and an access policy with its roles.

use super::RoleService;
use crate::shared::crud::CrudService;
use headla_access::Access;
use headla_core::*;

/// An access policy with the ids of the roles it is attached to (issue #1368).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct AccessPolicyWithRoles {
    pub policy: AccessPolicy,
    pub roles: Vec<String>,
}

/// A role with the users holding it and the ids of the access policies attached to it.
#[derive(Debug, Default)]
pub struct RoleWithMembers {
    pub role: Role,
    pub members: Vec<String>,
    pub policies: Vec<String>,
}

/// Columns the role list can be sorted by.
pub(super) const ROLE_SORT: [&str; 4] = ["name", "description", "members", "kind"];

impl RoleWithMembers {
    /// `role` of `a` before anyone read who holds it.
    fn unread(a: &Access, role: &Role) -> RoleWithMembers {
        RoleWithMembers {
            role: role.clone(),
            members: vec![],
            policies: a.attached_to(&role.id).collect(),
        }
    }

    /// Every role of `a` like that, in the stored order.
    fn all_unread(a: &Access) -> Vec<RoleWithMembers> {
        a.roles.iter().map(|r| Self::unread(a, r)).collect()
    }

    /// One column of the role list, for sorting; the kind puts the built-in roles before the custom ones.
    pub(super) fn sort_key(&self, key: &str) -> SortKey {
        match key {
            "name" => SortKey::text(&self.role.name),
            "description" => SortKey::opt_text(Some(&self.role.description)),
            "kind" => SortKey::Num(if self.role.built_in() { 0.0 } else { 1.0 }),
            _ => SortKey::Num(self.members.len() as f64),
        }
    }
}

impl RoleService {
    pub(super) async fn with_members(&self, a: &Access, role: &Role) -> ApiResult<RoleWithMembers> {
        let mut one = RoleWithMembers::unread(a, role);
        self.read_members(std::slice::from_mut(&mut one)).await?;
        Ok(one)
    }

    /// Every role of `a`, in the stored order.
    pub(super) async fn all_with_members(&self, a: &Access) -> ApiResult<Vec<RoleWithMembers>> {
        let mut all = RoleWithMembers::all_unread(a);
        self.read_members(&mut all).await?;
        Ok(all)
    }

    /// Read who holds each of `roles`.
    async fn read_members(&self, roles: &mut [RoleWithMembers]) -> ApiResult<()> {
        for r in roles {
            r.members = self.roles.members(&r.role.id).await?;
        }
        Ok(())
    }

    /// Every role, sorted by `sort` (keys: name, description, members, kind); with no sort, in the stored order (issue #736): the
    /// administrators first, then the other roles by name.
    pub async fn list(&self, sort: &[String], acc: &Caller) -> ApiResult<Vec<RoleWithMembers>> {
        self.list_by(&Query::sorted_by(sort), acc).await
    }

    /// The roles for the query `ask`, of which `sort`, `limit`, `offset` and `page` are applied. The members are read of the roles of the
    /// page only, unless they give the order (issue #1656).
    pub async fn list_by(&self, ask: &Query, acc: &Caller) -> ApiResult<Vec<RoleWithMembers>> {
        let a = self.require(acc, "headla:roles", "select").await?;
        let by_members = parse_sort(&ask.sort, &ROLE_SORT)?
            .iter()
            .any(|(key, _)| key == "members");
        let mut all = match by_members {
            true => self.all_with_members(&a).await?,
            false => RoleWithMembers::all_unread(&a),
        };
        sort_by_keys(&mut all, &ask.sort, &ROLE_SORT, RoleWithMembers::sort_key)?;
        let mut page = ask.page_of(all)?;
        if !by_members {
            self.read_members(&mut page).await?;
        }
        Ok(page)
    }
}

#[cfg(test)]
#[path = "members_tests.rs"]
mod tests;
