//! What the members of a role hold beyond it: the roles it is based on (issue #1096) and the access policies attached to it and to these
//! (issue #1327). The one place that reads the chain of bases, safe against a loop in the database, and the links to the policies.

use super::Snapshot;
use crate::access::Role;
use std::collections::{BTreeSet, HashSet};

impl Snapshot {
    /// The ids of the bases of the role with the id `role`: its base, the base of that base and so on, nearest first and
    /// without the role itself. The chain ends before a role it has already passed, a role that does not exist, a built-in
    /// role and a superuser role; it is empty when `role` is one of these.
    pub fn base_chain(&self, role: &str) -> Vec<String> {
        let Some(start) = self.in_a_chain(role) else {
            return vec![];
        };
        let mut passed = HashSet::from([start.id.as_str()]);
        let mut chain = vec![];
        let mut last = start;
        while let Some(base) = last.based_on.as_deref().and_then(|id| self.in_a_chain(id)) {
            if !passed.insert(&base.id) {
                break;
            }
            chain.push(base.id.clone());
            last = base;
        }
        chain
    }

    /// The ids whose grants the members of the roles with the ids `roles` hold beyond these: every role in their chains of bases, and
    /// every access policy attached to one of `roles` or of those bases. Sorted, each once, without any of `roles`. The built-in roles
    /// and a superuser role add nothing: they have no base and take no policy.
    pub fn held(&self, roles: &[String]) -> Vec<String> {
        let mut held = BTreeSet::new();
        for own in roles.iter().filter_map(|id| self.in_a_chain(id)) {
            let bases = self.base_chain(&own.id);
            for role in std::iter::once(&own.id).chain(&bases) {
                held.extend(self.attached_to(role));
            }
            held.extend(bases);
        }
        held.into_iter().filter(|id| !roles.contains(id)).collect()
    }

    /// The ids of the access policies attached to the role with the id `role`. A link to anything else gives nothing: one to the
    /// administrator role would make every member an administrator.
    pub fn attached_to<'a>(&'a self, role: &'a str) -> impl Iterator<Item = String> + 'a {
        let is_policy = |id: &str| self.policies.iter().any(|p| p.id == id);
        self.role_policies
            .iter()
            .filter(move |link| link.role_id == role && is_policy(&link.policy_id))
            .map(|link| link.policy_id.clone())
    }

    /// The ids of the roles the access policy with the id `policy` is attached to (issue #1368).
    pub fn roles_with<'a>(&'a self, policy: &'a str) -> impl Iterator<Item = String> + 'a {
        self.role_policies
            .iter()
            .filter(move |link| link.policy_id == policy)
            .map(|link| link.role_id.clone())
    }

    /// The role with this id, when it can be part of a chain: neither built-in nor a superuser role.
    fn in_a_chain(&self, id: &str) -> Option<&Role> {
        self.roles
            .iter()
            .find(|r| r.id == id && !r.built_in() && !r.is_superuser)
    }
}

#[cfg(test)]
#[path = "held_tests.rs"]
mod tests;
