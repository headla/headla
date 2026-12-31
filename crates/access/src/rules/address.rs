//! The address list of a role: a role can hold the networks its people and tokens may come from (issue #1173), and those of the roles
//! based on it (issue #1197); and what a list has to be before it is saved (issue #1272).

use super::limiting_roles;
use headla_core::net::cidr::Network;
use headla_core::*;
use std::net::IpAddr;

/// May a caller who holds the roles `own` come from `address` (None: not known)? Every role of `own`, and every role these are based
/// on, that has a list must hold the address, so the strictest list wins; a role with an empty list allows any address. The lists of
/// the public role and the signed-in role are ignored. An entry that is no network matches nothing, so a list of only such entries
/// refuses everyone.
pub fn address_allowed(snapshot: &Snapshot, own: &[String], address: Option<IpAddr>) -> bool {
    let holds = |entry: &String, ip| Network::parse(entry).is_ok_and(|n| n.contains(ip));
    lists(snapshot, own)
        .all(|list| address.is_some_and(|ip| list.iter().any(|entry| holds(entry, ip))))
}

/// The address lists that bind a caller who holds the roles `own`: those of these roles and of every role they are based on, without
/// the empty ones, which limit nobody, and those of the public role and the signed-in role, which are ignored.
pub(super) fn lists<'a>(
    snapshot: &'a Snapshot,
    own: &'a [String],
) -> impl Iterator<Item = &'a [String]> {
    limiting_roles(snapshot, own)
        .filter(|role| !role.built_in() && !role.ip_allow.is_empty())
        .map(|role| role.ip_allow.as_slice())
}

/// Would `role`, once it is based on `base`, refuse the `caller` who bases it on that, because the lists of `base` and of the roles it is
/// based on bind them too (issue #1387)? Never a caller who does not hold `role` or one based on it.
pub(super) fn locks_out(snapshot: &Snapshot, base: &Role, role: &Role, caller: &Caller) -> bool {
    let lists = std::slice::from_ref(&base.id);
    binds(snapshot, role, caller) && !address_allowed(snapshot, lists, address_of(caller))
}

/// Do the limits of `role` bind `caller`, because they hold it or one based on it?
fn binds(snapshot: &Snapshot, role: &Role, caller: &Caller) -> bool {
    limiting_roles(snapshot, &caller.roles).any(|r| r.id == role.id)
}

/// The address `caller` comes from; None when it is not known.
fn address_of(caller: &Caller) -> Option<IpAddr> {
    caller.ip.as_deref().and_then(|ip| ip.parse().ok())
}

/// The most entries one list may have.
const MAX_ENTRIES: usize = 100;

/// The list `entries` as `role` keeps it: each entry in its normal form (`203.0.113.7` is `203.0.113.7/32`), without repeats. An empty
/// list, which limits nobody, is always right. Refused, naming `ip_allow`: a list on the public role or the signed-in role, where it
/// would be ignored; too many entries; an entry that is no network; and a list that does not hold the present address of a `caller`
/// whom it would bind, because they hold the role or one based on it in `snapshot`, which would lock them out. A caller whose address
/// is not known is refused too, as [`address_allowed`] does.
pub fn check_list(
    snapshot: &Snapshot,
    entries: &[String],
    role: &Role,
    caller: &Caller,
) -> ApiResult<Vec<String>> {
    let refused = |why: String| Err(ApiError::field("ip_allow", why));
    if entries.is_empty() {
        return Ok(vec![]);
    }
    if role.built_in() {
        return refused(
            "The public role and the signed-in role can't have an address list.".into(),
        );
    }
    if entries.len() > MAX_ENTRIES {
        return refused(format!(
            "An address list has at most {MAX_ENTRIES} entries."
        ));
    }
    let address = address_of(caller);
    let mut kept: Vec<String> = vec![];
    let mut inside = false;
    for entry in entries {
        let network = match Network::parse(entry) {
            Ok(network) => network,
            Err(why) => return refused(format!("{why}.")),
        };
        inside = inside || address.is_some_and(|ip| network.contains(ip));
        let normal = network.to_string();
        if !kept.contains(&normal) {
            kept.push(normal);
        }
    }
    if !inside && binds(snapshot, role, caller) {
        return refused(
            "The list must hold the address you use now: you hold this role, or one based on it, and would lock yourself out.".into(),
        );
    }
    Ok(kept)
}

#[cfg(test)]
#[path = "address_tests.rs"]
mod tests;
