//! "Based on" of a role (issue #1367): the roles the select offers, the line under it, the chain of roles a role is based on, and with the
//! access policies (issue #1369) everything that reaches a role. Pure logic, so it is unit-tested. What all of it gives in a cell of the
//! Access table is in `joined.rs`.

use crate::i18n::{isolate, t};
use headla_core::access::ADMINISTRATOR_KEY;
use headla_wire::access::{AccessPolicy, Role};
use std::collections::HashSet;

/// Does a role stand alone? The built-in roles and the Administrator role neither have a base nor can be one.
fn stands_alone(role: &Role) -> bool {
    role.built_in || role.is_superuser || role.key.as_deref() == Some(ADMINISTRATOR_KEY)
}

/// Does the Details tab of `role` show "Based on"? Not for the built-in roles and the Administrator role.
pub fn base_shown(role: &Role) -> bool {
    !stands_alone(role)
}

/// The roles the select offers for `role`: all but itself, the built-in roles and the administrator roles. The server refuses the
/// rest (a loop) and its reason is shown under the field.
pub fn base_options<'a>(role: &Role, roles: &'a [Role]) -> Vec<&'a Role> {
    roles
        .iter()
        .filter(|r| r.id != role.id && !stands_alone(r))
        .collect()
}

/// The line under the field: what a base means, or that there is none.
pub fn base_help(base: &str, roles: &[Role]) -> String {
    match roles.iter().find(|r| !base.is_empty() && r.id == base) {
        Some(r) => t!("access-details-based-on-help", base = isolate(&r.name)),
        None => t!("access-details-based-on-help-none"),
    }
}

/// The roles `role` is based on, the nearest first. The walk stops at a loop and at a role that cannot be a base, as the server's does.
pub fn chain_of<'a>(role: &str, roles: &'a [Role]) -> Vec<&'a Role> {
    let find = |id: &str| roles.iter().find(|r| r.id == id && !stands_alone(r));
    let mut chain: Vec<&Role> = vec![];
    let mut next = find(role).and_then(|r| r.based_on.as_deref());
    while let Some(base) = next.and_then(find) {
        if base.id == role || chain.iter().any(|r| r.id == base.id) {
            break;
        }
        chain.push(base);
        next = base.based_on.as_deref();
    }
    chain
}

/// A base or an access policy that reaches a role, and the role whose page manages it.
#[derive(Debug, Clone, PartialEq)]
pub struct Source {
    pub id: String,
    pub name: String,
    /// The source is an access policy, which has no page of a role; otherwise a base role.
    pub policy: bool,
    /// The base itself, or the role (this one or a base) that has the access policy attached.
    pub holder: String,
    pub holder_name: String,
}

impl Source {
    fn new((id, name): (&str, &str), policy: bool, holder: &Role) -> Self {
        Self {
            id: id.to_string(),
            name: name.to_string(),
            policy,
            holder: holder.id.clone(),
            holder_name: holder.name.clone(),
        }
    }
}

/// Everything that reaches `role`, the nearest first: its access policies, then its base with the policies of the base, and so on.
/// `named` gives the policies their names. A policy that reaches the role twice is there once, where it is nearest, as the server counts it.
pub fn sources_of(role: &str, roles: &[Role], named: &[AccessPolicy]) -> Vec<Source> {
    let policies = |holder: &Role| -> Vec<Source> {
        let name = |id: &str| named.iter().find(|p| p.id == id).map(|p| p.name.clone());
        let attached = holder.access_policies.iter();
        attached
            .map(|id| Source::new((id, &name(id).unwrap_or_else(|| id.clone())), true, holder))
            .collect()
    };
    let own = roles.iter().find(|r| r.id == role).map(policies);
    let mut found = own.unwrap_or_default();
    for base in chain_of(role, roles) {
        found.push(Source::new((&base.id, &base.name), false, base));
        found.extend(policies(base));
    }
    let mut met = HashSet::new();
    found.retain(|source| met.insert(source.id.clone()));
    found
}

#[cfg(test)]
#[path = "base_tests.rs"]
mod tests;
