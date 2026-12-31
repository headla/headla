//! Which roles limit a caller (issue #1197): the grants of a base come with its limits, or a role based on it would be a way around them;
//! and whether a token for one role would be a way around the limits of its maker's other roles (issue #1854).

use super::address::lists;
use headla_core::net::cidr::Network;
use headla_core::{Role, Snapshot};
use std::collections::BTreeSet;

/// The roles whose limits (two-factor sign-in, the address list) bind a caller who holds the roles `own` (ids or keys): those roles
/// and every role in their base chains. A role that several of them are based on comes once for each. The other direction does not
/// count: a role based on one of `own` is not among them.
pub(crate) fn limiting_roles<'a>(
    snapshot: &'a Snapshot,
    own: &'a [String],
) -> impl Iterator<Item = &'a Role> {
    own.iter()
        .filter_map(|reference| snapshot.role(reference))
        .flat_map(|role| {
            let bases = snapshot.base_chain(&role.id).into_iter();
            std::iter::once(role).chain(bases.filter_map(|id| snapshot.role(&id)))
        })
}

/// Would a token for `role` be free of a limit that binds a person who holds the roles `own` (issue #1854)? It would when `own` have a
/// block that `role` does not have, or an address list that `role` does not have, each with the roles it is based on and their access
/// policies. A list counts as had when every network of one list of `role` lies inside a network of it (issue #1888), so the token comes
/// from no address the person may not come from. An entry that is no network allows no address.
pub fn escapes_limits(snapshot: &Snapshot, own: &[String], role: &str) -> bool {
    let chosen = [role.to_string()];
    if !blocks(snapshot, own).is_subset(&blocks(snapshot, &chosen)) {
        return true;
    }
    let kept = |list: &[String]| {
        let inside = |small: Network| networks(list).any(|wide| small.is_inside(&wide));
        lists(snapshot, &chosen).any(|had| networks(had).all(inside))
    };
    !lists(snapshot, own).all(kept)
}

/// The networks of an address list, without the entries that are none.
fn networks(list: &[String]) -> impl Iterator<Item = Network> + '_ {
    list.iter().filter_map(|entry| Network::parse(entry).ok())
}

/// What the roles `own`, with the roles they are based on and their access policies, block: (collection or system area, privilege).
fn blocks<'a>(snapshot: &'a Snapshot, own: &[String]) -> BTreeSet<(&'a str, &'a str)> {
    let held = snapshot.held(own);
    let denies = snapshot.grants.iter().filter(|g| g.denies());
    denies
        .filter(|g| own.contains(&g.role_id) || held.contains(&g.role_id))
        .map(|g| (g.collection.as_str(), g.privilege.as_str()))
        .collect()
}

#[cfg(test)]
#[path = "limits_tests.rs"]
mod tests;
